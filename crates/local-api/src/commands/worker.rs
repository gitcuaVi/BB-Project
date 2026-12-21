//! Một thread duy nhất sở hữu `SessionEngine`: nhận command qua bounded queue và poll timer vòng.
//! Engine và store blocking không bao giờ chạy trên async executor.
use super::native_round::{NativeRoundAction, NativeRoundCursor, NativeRoundStatus};
use super::native_session::NativeSessionError;
use super::voice_bridge::{AnnouncingVoice, VoiceBridge};
use super::wire::VoiceAction;
use super::wire::{
    CommandAction, CommandEffect, CommandOutcome, CommandResult, ErrorCode, GameState,
    ParsedCommand, RoundAction,
};
use super::{CommandRuntimeConfig, EngineStore, RuntimeClock, StoreFailure};
use crate::Readiness;
use crate::sync::{StateStream, build_view};
use live_quiz_domain::{MonotonicMs, Platform, RoundState, ids::ClockEpochId};
use live_quiz_domain::{RoundId, SessionId};
use live_quiz_game_engine::rounds::VoiceCompletion;
use live_quiz_game_engine::{
    CommandId, EngineError, SessionCommand, SessionEngine, SessionError, SessionEvent,
    SessionState, SessionTime,
    rounds::{RoundClock, RoundCommand, RoundError, RoundEvent, RoundTiming, RoundView},
};
use live_quiz_voice_runtime::{JobId, JobStatus, PlaybackObservation as QueueObservation};
use serde_json::Value;
use std::{
    collections::{HashMap, VecDeque},
    sync::{
        Arc, Mutex, PoisonError,
        mpsc::{Receiver, RecvTimeoutError},
    },
    time::{Duration, Instant},
};
use tokio::sync::oneshot;

/// Đủ cho một phiên tối đa 500 vòng × 4 command cộng lifecycle; evict FIFO.
pub(crate) const RESULT_CACHE_ENTRIES: usize = 4096;
/// Giới hạn số transition tự động mỗi lần poll để không chặn command queue.
const MAX_POLL_TRANSITIONS: usize = 8;

pub(crate) enum Request {
    MuteState {
        reply: oneshot::Sender<super::mute::MuteState>,
    },
    SetVoiceMuted {
        command: super::mute::MuteCommand,
        reply: oneshot::Sender<super::mute::MuteResult>,
    },
    Execute {
        command: ParsedCommand,
        start_readiness: Option<Readiness>,
        reply: oneshot::Sender<Reply>,
    },
    Ingest {
        json: Vec<u8>,
        required_platform: Option<Platform>,
        expected_round: Option<(SessionId, RoundId)>,
        reply: oneshot::Sender<super::ingress::IngestOutcome>,
    },
    NativeRound {
        session_id: SessionId,
        round_id: RoundId,
        reply: oneshot::Sender<Option<RoundView>>,
    },
    RoundControlStatus {
        reply: oneshot::Sender<Option<NativeRoundStatus>>,
    },
    RoundControlApply {
        cursor: NativeRoundCursor,
        action: NativeRoundAction,
        command_id: CommandId,
        reply: oneshot::Sender<Result<(), NativeSessionError>>,
    },
    NativeSetVoiceMuted {
        command_id: CommandId,
        expected_revision: u64,
        is_muted: bool,
        reply: oneshot::Sender<Result<(), NativeSessionError>>,
    },
    /// Provider thread trả audio (WAV) hoặc lỗi cho job đang generating.
    VoiceGenerated {
        id: JobId,
        audio: Result<Vec<u8>, ()>,
    },
    /// ACK từ Overlay qua `PlaybackAckSink` của Local API.
    VoiceAck {
        id: JobId,
        observation: QueueObservation,
    },
    Shutdown,
}

#[derive(Debug)]
pub(crate) enum Reply {
    Completed {
        result: CommandResult,
        duplicate: bool,
    },
    PreflightBlocked,
}

/// Lỗi runtime gần nhất (poll/internal), để Studio hiển thị thay vì nuốt lỗi.
pub(crate) type RuntimeErrorSlot = Arc<Mutex<Option<String>>>;

#[derive(Default)]
struct ResultCache {
    entries: HashMap<String, (ParsedCommand, CommandResult)>,
    order: VecDeque<String>,
}
impl ResultCache {
    fn get(&self, command_id: &str) -> Option<&(ParsedCommand, CommandResult)> {
        self.entries.get(command_id)
    }
    fn insert(&mut self, command: ParsedCommand, result: CommandResult) {
        let key = command.command_id.as_str().to_owned();
        if self
            .entries
            .insert(key.clone(), (command, result))
            .is_none()
        {
            self.order.push_back(key);
        }
        while self.order.len() > RESULT_CACHE_ENTRIES {
            if let Some(oldest) = self.order.pop_front() {
                self.entries.remove(&oldest);
            }
        }
    }
}

struct Rejection {
    code: ErrorCode,
    actual_state: Option<GameState>,
}
impl From<ErrorCode> for Rejection {
    fn from(code: ErrorCode) -> Self {
        Self {
            code,
            actual_state: None,
        }
    }
}

struct Accepted {
    effect: CommandEffect,
    replayed: bool,
    processed_at: SessionTime,
}

pub(crate) struct Worker<S: EngineStore> {
    pub(crate) engine: SessionEngine<S>,
    pub(crate) classify: fn(&S::Error) -> StoreFailure,
    pub(crate) clock: Arc<dyn RuntimeClock>,
    pub(crate) epoch: ClockEpochId,
    pub(crate) timing: RoundTiming,
    pub(crate) errors: RuntimeErrorSlot,
    fallback_time: SessionTime,
    cache: ResultCache,
    stream: StateStream,
    /// Dấu hiệu của view đã publish; đổi thì dựng view mới.
    published: Option<ViewMarker>,
    /// Ingress của các nguồn event trong session hiện tại: tối đa một nguồn (platform, room)
    /// cho mỗi nền tảng (ADR 0055).
    pub(crate) ingress: Vec<super::ingress::ActiveIngress>,
    /// Voice runtime (10.04b); `None` khi không cấu hình provider.
    pub(crate) voice: Option<VoiceBridge>,
    pub(super) mute: super::mute::MuteControl,
}

/// (session, revision, round_sequence, answer đã nhận, số participant) và voice view. Answer,
/// participant và voice đổi mà không cần transition của Engine.
type ViewMarker = (Option<(String, u64, u64, usize, usize)>, Option<Value>);

pub(crate) struct WorkerParts<S: EngineStore> {
    pub(crate) engine: SessionEngine<S>,
    pub(crate) classify: fn(&S::Error) -> StoreFailure,
    pub(crate) clock: Arc<dyn RuntimeClock>,
    pub(crate) epoch: ClockEpochId,
    pub(crate) errors: RuntimeErrorSlot,
    pub(crate) fallback_time: SessionTime,
    pub(crate) stream: StateStream,
    pub(crate) voice: Option<VoiceBridge>,
}

impl<S: EngineStore> Worker<S> {
    pub(crate) fn new(parts: WorkerParts<S>, config: &CommandRuntimeConfig) -> Self {
        let mute = super::mute::MuteControl::new(parts.epoch.clone());
        Self {
            engine: parts.engine,
            classify: parts.classify,
            clock: parts.clock,
            epoch: parts.epoch,
            timing: config.timing,
            errors: parts.errors,
            fallback_time: parts.fallback_time,
            cache: ResultCache::default(),
            stream: parts.stream,
            published: None,
            ingress: Vec::new(),
            voice: parts.voice,
            mute,
        }
    }

    /// Đồng bộ voice queue với vòng đang công bố (10.04b). Không có provider → không làm gì;
    /// Engine kết thúc announcing bằng timeout như trước.
    fn sync_voice(&mut self) {
        if self.mute.is_muted() {
            if let Some(bridge) = &self.voice {
                bridge.cancel_all();
            }
            if let Ok(Some(round)) = self.engine.round_view()
                && round.round_state == RoundState::Announcing
                && let Some(job) = round
                    .voice_job_id
                    .and_then(|id| JobId::new(id.as_str()).ok())
            {
                self.finish_voice(&job, VoiceCompletion::Cancelled);
            }
            return;
        }
        let Some(bridge) = &self.voice else {
            return;
        };
        let announcing = match (self.engine.snapshot(), self.engine.round_view()) {
            (Some(session), Ok(Some(round)))
                if !session.state().is_terminal()
                    && round.round_state == RoundState::Announcing =>
            {
                round
                    .result
                    .as_ref()
                    .zip(round.voice_job_id.as_ref())
                    .map(|(result, job)| AnnouncingVoice {
                        job_id: job.as_str().to_owned(),
                        round_id: round.round_id.as_str().to_owned(),
                        session_id: session.session_id().as_str().to_owned(),
                        announcement: live_quiz_voice_runtime::announce(result),
                    })
            }
            _ => None,
        };
        if let Some(id) = bridge.sync(announcing) {
            self.finish_voice(&id, VoiceCompletion::Failed);
        }
    }

    /// ACK từ Overlay: queue quyết định có kết thúc job không; nếu có, báo Engine.
    fn voice_ack(&mut self, id: &JobId, observation: QueueObservation) {
        let Some(status) = self
            .voice
            .as_ref()
            .and_then(|bridge| bridge.observe(id, observation))
        else {
            return;
        };
        let completion = match status {
            JobStatus::Completed => VoiceCompletion::Completed,
            JobStatus::Failed => VoiceCompletion::Failed,
            _ => return,
        };
        self.finish_voice(id, completion);
    }

    /// Báo Engine voice của vòng đã kết thúc (ACK hoặc provider lỗi). Engine bỏ qua nếu vòng
    /// đã rời announcing; deadline vẫn authoritative.
    fn finish_voice(&mut self, id: &JobId, completion: VoiceCompletion) {
        let (Some(clock), Ok(round)) = (self.round_clock(), RoundId::new(id.as_str())) else {
            return;
        };
        if let Err(error) = self.engine.finish_round_voice(&round, completion, clock) {
            self.record_error(&error);
        }
    }

    /// Durable round command; apply queue cancellation only after the Engine commit.
    fn cancel_voice(
        &mut self,
        command: &ParsedCommand,
        session_id: &live_quiz_domain::SessionId,
        round_id: &RoundId,
        now: SessionTime,
    ) -> Result<Accepted, Rejection> {
        let accepted = self.round(
            RoundCommand::CancelVoice {
                command_id: command.command_id.clone(),
                session_id: session_id.clone(),
                round_id: round_id.clone(),
            },
            command.expected_state.map(|state| state.round_state),
            &command.action,
            now,
        )?;
        if !accepted.replayed
            && let Some(bridge) = &self.voice
        {
            bridge.cancel_round(round_id);
        }
        Ok(accepted)
    }

    /// Publish view khi state Engine đã đổi. Gọi trên worker thread sau command/poll.
    fn publish_if_changed(&mut self) {
        self.sync_voice();
        let voice = self.voice.as_ref().map(VoiceBridge::view);
        let buffered = self
            .engine
            .round_view()
            .ok()
            .flatten()
            .map_or(0, |round| round.buffered_answers);
        let engine_marker = self.engine.session_view().map(|session| {
            (
                session.session_id.as_str().to_owned(),
                session.revision.get(),
                session.round_sequence.get(),
                buffered,
                session.leaderboard.participants_count(),
            )
        });
        let marker = (engine_marker, voice.clone());
        if self.published.as_ref() == Some(&marker) {
            return;
        }
        match build_view(&self.engine, self.timing.countdown_ms().get(), voice) {
            Ok(view) => {
                self.stream.publish(view);
                self.published = Some(marker);
            }
            // Không cập nhật marker để lần sau thử lại; lỗi hiển thị qua last_runtime_error.
            Err(error) => self.record_error(&error),
        }
    }

    pub(crate) fn run(
        mut self,
        receiver: Receiver<Request>,
        poll_interval: Duration,
    ) -> SessionEngine<S> {
        // Instant chỉ dùng để lên lịch poll; thời gian nghiệp vụ lấy từ RuntimeClock.
        let mut last_poll = Instant::now();
        // View ban đầu (có thể là session restore từ SQLite) trước khi nhận command.
        self.publish_if_changed();
        loop {
            let wait = poll_interval.saturating_sub(last_poll.elapsed());
            match receiver.recv_timeout(wait) {
                Ok(Request::MuteState { reply }) => {
                    let _ = reply.send(self.mute.state());
                }
                Ok(Request::SetVoiceMuted { command, reply }) => {
                    let result = self.mute.apply(command);
                    self.publish_if_changed();
                    // An HTTP timeout discards only the receiver, not the accepted receipt.
                    let _ = reply.send(result);
                }
                Ok(Request::Execute {
                    command,
                    start_readiness,
                    reply,
                }) => {
                    let outcome = self.execute(command, start_readiness.as_ref());
                    // Delta phát trước khi trả kết quả để UI không thấy result trước state.
                    self.publish_if_changed();
                    // Caller đã timeout thì không còn receiver; kết quả vẫn nằm trong cache và
                    // journal, retry cùng command_id sẽ nhận `duplicate`.
                    let _ = reply.send(outcome);
                }
                Ok(Request::Ingest {
                    json,
                    required_platform,
                    expected_round,
                    reply,
                }) => {
                    let outcome = match expected_round {
                        Some((session_id, round_id))
                            if self.native_round(&session_id, &round_id).is_none() =>
                        {
                            super::ingress::IngestOutcome::Rejected("stale_round")
                        }
                        _ => self.ingest(&json, required_platform),
                    };
                    self.publish_if_changed();
                    // Như command: caller timeout thì kết quả không còn người nhận.
                    let _ = reply.send(outcome);
                }
                Ok(Request::NativeRound {
                    session_id,
                    round_id,
                    reply,
                }) => {
                    let _ = reply.send(self.native_round(&session_id, &round_id));
                }
                Ok(Request::RoundControlStatus { reply }) => {
                    let _ = reply.send(self.round_control_status());
                }
                Ok(Request::RoundControlApply {
                    cursor,
                    action,
                    command_id,
                    reply,
                }) => {
                    let result = self.apply_round_control(cursor, action, command_id);
                    self.publish_if_changed();
                    let _ = reply.send(result);
                }
                Ok(Request::NativeSetVoiceMuted {
                    command_id,
                    expected_revision,
                    is_muted,
                    reply,
                }) => {
                    let result =
                        self.apply_native_voice_mute(command_id, expected_revision, is_muted);
                    self.publish_if_changed();
                    let _ = reply.send(result);
                }
                Ok(Request::VoiceGenerated { id, audio }) => {
                    let failed = self
                        .voice
                        .as_ref()
                        .and_then(|bridge| bridge.generated(&id, audio));
                    if failed.is_some() {
                        self.finish_voice(&id, VoiceCompletion::Failed);
                    }
                    self.publish_if_changed();
                }
                Ok(Request::VoiceAck { id, observation }) => {
                    self.voice_ack(&id, observation);
                    self.publish_if_changed();
                }
                Ok(Request::Shutdown) | Err(RecvTimeoutError::Disconnected) => break,
                Err(RecvTimeoutError::Timeout) => {}
            }
            if last_poll.elapsed() >= poll_interval {
                self.poll();
                self.publish_if_changed();
                last_poll = Instant::now();
            }
        }
        self.engine
    }

    pub(super) fn execute(
        &mut self,
        command: ParsedCommand,
        start_readiness: Option<&Readiness>,
    ) -> Reply {
        let now = self.now_utc();
        if let Some((cached, result)) = self.cache.get(command.command_id.as_str()) {
            if *cached == command {
                return Reply::Completed {
                    result: result.clone(),
                    duplicate: true,
                };
            }
            return Reply::Completed {
                result: CommandResult::rejected(
                    command.command_id,
                    now,
                    ErrorCode::CommandIdConflict,
                ),
                duplicate: false,
            };
        }
        let dispatched = match self.engine.registered_command(&command.command_id) {
            Ok(receipt) => {
                let registered = receipt.is_some();
                if !registered
                    && matches!(command.action, CommandAction::StartSession { .. })
                    && start_readiness.is_some_and(|readiness| !readiness.is_ready())
                {
                    // A transient preflight blocker must not consume the command ID.
                    return Reply::PreflightBlocked;
                }
                self.dispatch(&command, now, registered)
            }
            Err(error) => Err(self.reject(error, &command.action)),
        };
        let (outcome, duplicate, processed_at) = match dispatched {
            Ok(accepted) => (
                CommandOutcome::Accepted(accepted.effect),
                accepted.replayed,
                accepted.processed_at,
            ),
            Err(rejection) => (
                CommandOutcome::Rejected {
                    code: rejection.code,
                    actual_state: rejection.actual_state,
                },
                false,
                now,
            ),
        };
        let result = CommandResult {
            command_id: command.command_id.clone(),
            processed_at,
            outcome,
        };
        let cacheable = match &result.outcome {
            CommandOutcome::Accepted(_) => true,
            CommandOutcome::Rejected { code, .. } => code.is_cacheable(),
        };
        if cacheable {
            self.cache.insert(command, result.clone());
        }
        Reply::Completed { result, duplicate }
    }

    fn dispatch(
        &mut self,
        command: &ParsedCommand,
        now: SessionTime,
        registered: bool,
    ) -> Result<Accepted, Rejection> {
        // Retry của command đã commit bỏ qua optimistic check: Engine trả receipt gốc.
        if !registered && let Some(expected) = command.expected_state {
            match self.current_state() {
                None => return Err(ErrorCode::SessionNotFound.into()),
                Some(actual) if actual != expected => {
                    return Err(Rejection {
                        code: ErrorCode::ExpectedStateMismatch,
                        actual_state: Some(actual),
                    });
                }
                Some(_) => {}
            }
        }
        let expected = command.expected_state;
        match &command.action {
            CommandAction::StartSession {
                game_pack_id,
                game_pack_version,
            } => self.session(
                SessionCommand::Start {
                    command_id: command.command_id.clone(),
                    game_pack_id: game_pack_id.clone(),
                    game_pack_version: game_pack_version.clone(),
                },
                &command.action,
                now,
            ),
            CommandAction::Session {
                session_id,
                transition,
            } => self.session(
                SessionCommand::Transition {
                    command_id: command.command_id.clone(),
                    session_id: session_id.clone(),
                    expected_state: expected.map(|state| state.session_state),
                    transition: *transition,
                },
                &command.action,
                now,
            ),
            CommandAction::PrepareRound {
                session_id,
                question_id,
            } => self.round(
                RoundCommand::Prepare {
                    command_id: command.command_id.clone(),
                    session_id: session_id.clone(),
                    question_id: question_id.clone(),
                },
                expected.map(|state| state.round_state),
                &command.action,
                now,
            ),
            CommandAction::Round {
                session_id,
                round_id,
                action,
            } => {
                let (command_id, session_id, round_id) = (
                    command.command_id.clone(),
                    session_id.clone(),
                    round_id.clone(),
                );
                let round_command = match action {
                    RoundAction::Start => RoundCommand::Start {
                        command_id,
                        session_id,
                        round_id,
                    },
                    RoundAction::Close => RoundCommand::Close {
                        command_id,
                        session_id,
                        round_id,
                    },
                    RoundAction::Skip => RoundCommand::Skip {
                        command_id,
                        session_id,
                        round_id,
                    },
                };
                self.round(
                    round_command,
                    expected.map(|state| state.round_state),
                    &command.action,
                    now,
                )
            }
            CommandAction::Voice {
                session_id,
                round_id,
                action: VoiceAction::Cancel,
            } => self.cancel_voice(command, session_id, round_id, now),
            CommandAction::Voice {
                session_id,
                round_id,
                action: VoiceAction::Replay,
            } => {
                if (self.voice.is_none() || self.mute.is_muted()) && !registered {
                    return Err(ErrorCode::VoiceUnavailable.into());
                }
                self.round(
                    RoundCommand::ReplayVoice {
                        command_id: command.command_id.clone(),
                        session_id: session_id.clone(),
                        round_id: round_id.clone(),
                    },
                    expected.map(|state| state.round_state),
                    &command.action,
                    now,
                )
            }
        }
    }

    fn session(
        &mut self,
        command: SessionCommand,
        action: &CommandAction,
        now: SessionTime,
    ) -> Result<Accepted, Rejection> {
        match self.engine.execute(command, now) {
            Ok(outcome) => Ok(Accepted {
                effect: session_effect(&outcome.event),
                replayed: outcome.was_replayed,
                processed_at: outcome.event.occurred_at(),
            }),
            Err(error) => Err(self.reject(error, action)),
        }
    }

    fn round(
        &mut self,
        command: RoundCommand,
        expected: Option<RoundState>,
        action: &CommandAction,
        now: SessionTime,
    ) -> Result<Accepted, Rejection> {
        let clock = self.round_clock().ok_or(ErrorCode::InternalError)?;
        match self
            .engine
            .execute_round_checked(command, expected, clock, self.timing)
        {
            // RoundEvent không lưu UTC: replay sau restart dùng thời điểm tra cứu (xem ADR 0023).
            Ok(outcome) => Ok(Accepted {
                effect: round_effect(&outcome.event),
                replayed: outcome.was_replayed,
                processed_at: now,
            }),
            Err(error) => Err(self.reject(error, action)),
        }
    }

    fn reject(&self, error: EngineError<S::Error>, action: &CommandAction) -> Rejection {
        let code = match &error {
            EngineError::Session(source) => session_code(source),
            EngineError::Round(source) => round_code(source),
            EngineError::Store(source) => store_code((self.classify)(source), action),
        };
        let current = self.current_state();
        let code = if current.is_none() && code == ErrorCode::InvalidTransition {
            ErrorCode::SessionNotFound
        } else {
            code
        };
        if code == ErrorCode::InternalError {
            self.record_error(&error);
        }
        let shows_state = matches!(
            code,
            ErrorCode::InvalidTransition | ErrorCode::ExpectedStateMismatch
        );
        Rejection {
            code,
            actual_state: if shows_state { current } else { None },
        }
    }

    pub(crate) fn poll(&mut self) {
        if self.engine.needs_round_recovery() {
            return;
        }
        let Some(clock) = self.round_clock() else {
            return;
        };
        for _ in 0..MAX_POLL_TRANSITIONS {
            match self.engine.poll_round(clock.clone()) {
                // Publish từng transition để client thấy mọi state trung gian (ví dụ scoring).
                Ok(Some(_)) => self.publish_if_changed(),
                Ok(None) => break,
                Err(error) => {
                    self.record_error(&error);
                    break;
                }
            }
        }
    }

    fn native_round(&self, session_id: &SessionId, round_id: &RoundId) -> Option<RoundView> {
        self.engine
            .session_view()
            .filter(|session| session.session_id == session_id && !session.state.is_terminal())?;
        match self.engine.round_view() {
            Ok(round) => round.filter(|view| &view.round_id == round_id),
            Err(error) => {
                self.record_error(&error);
                None
            }
        }
    }

    fn current_state(&self) -> Option<GameState> {
        self.engine.snapshot().map(|snapshot| GameState {
            session_state: snapshot.state(),
            round_state: snapshot.round_state(),
        })
    }

    pub(super) fn round_clock(&self) -> Option<RoundClock> {
        let now = MonotonicMs::new(self.clock.monotonic_ms());
        match now {
            Ok(now) => Some(RoundClock {
                epoch: self.epoch.clone(),
                now,
            }),
            Err(error) => {
                self.record_error(&error);
                None
            }
        }
    }

    pub(super) fn now_utc(&self) -> SessionTime {
        clamp_utc(self.clock.unix_millis(), self.fallback_time)
    }

    pub(super) fn record_error(&self, error: &dyn std::fmt::Display) {
        let mut slot = self.errors.lock().unwrap_or_else(PoisonError::into_inner);
        *slot = Some(error.to_string());
    }
}

/// SessionTime giới hạn tới năm 9999; clamp thay vì panic khi đồng hồ hệ thống bất thường.
/// `fallback` là mốc đã validate lúc spawn, chỉ dùng nếu clamp vẫn bị từ chối.
pub(crate) fn clamp_utc(unix_millis: u64, fallback: SessionTime) -> SessionTime {
    const MAX_SESSION_MILLIS: u64 = 253_402_300_799_999;
    SessionTime::from_unix_millis(unix_millis.min(MAX_SESSION_MILLIS)).unwrap_or(fallback)
}

fn session_effect(event: &SessionEvent) -> CommandEffect {
    let snapshot = event.snapshot();
    CommandEffect {
        session_id: snapshot.session_id().clone(),
        round_id: None,
        resulting_state: GameState {
            session_state: snapshot.state(),
            round_state: snapshot.round_state(),
        },
    }
}

fn round_effect(event: &RoundEvent) -> CommandEffect {
    let checkpoint = event.checkpoint();
    CommandEffect {
        session_id: checkpoint.session_id().clone(),
        round_id: Some(checkpoint.round_id().clone()),
        resulting_state: GameState {
            // Round command chỉ được chấp nhận khi session active.
            session_state: SessionState::Active,
            round_state: checkpoint.state(),
        },
    }
}

fn session_code(error: &SessionError) -> ErrorCode {
    match error {
        SessionError::NoSession | SessionError::SessionMismatch => ErrorCode::SessionNotFound,
        SessionError::SessionInUse => ErrorCode::SessionAlreadyActive,
        SessionError::ExpectedStateMismatch => ErrorCode::ExpectedStateMismatch,
        SessionError::InvalidTransition { .. } => ErrorCode::InvalidTransition,
        SessionError::CommandConflict => ErrorCode::CommandIdConflict,
        SessionError::ParticipantLimit
        | SessionError::InvalidSnapshot
        | SessionError::InvalidEvent
        | SessionError::Validation(_)
        | SessionError::Leaderboard(_) => ErrorCode::InternalError,
    }
}

fn round_code(error: &RoundError) -> ErrorCode {
    match error {
        RoundError::NoRound
        | RoundError::NotActive
        | RoundError::InvalidState
        | RoundError::RoundInProgress
        | RoundError::RecoveryRequired => ErrorCode::InvalidTransition,
        RoundError::WrongRound => ErrorCode::RoundMismatch,
        RoundError::WrongSession => ErrorCode::SessionNotFound,
        RoundError::ExpectedStateMismatch => ErrorCode::ExpectedStateMismatch,
        RoundError::CommandConflict => ErrorCode::CommandIdConflict,
        RoundError::QuestionsExhausted => ErrorCode::NoRemainingQuestions,
        RoundError::InvalidCheckpoint
        | RoundError::InvalidEvent
        | RoundError::ClockEpochMismatch
        | RoundError::ClockWentBack
        | RoundError::BufferFull
        | RoundError::EventConflict
        | RoundError::OutsideWindow
        | RoundError::InvalidTiming
        | RoundError::Validation(_)
        | RoundError::Scoring(_)
        | RoundError::Leaderboard(_) => ErrorCode::InternalError,
    }
}

/// Store không phân biệt "pack chưa ready" với "không còn câu"; ngữ cảnh command quyết định.
fn store_code(failure: StoreFailure, action: &CommandAction) -> ErrorCode {
    match (failure, action) {
        (StoreFailure::ContentUnavailable, CommandAction::StartSession { .. }) => {
            ErrorCode::GamePackUnavailable
        }
        (
            StoreFailure::ContentUnavailable,
            CommandAction::PrepareRound {
                question_id: Some(_),
                ..
            },
        ) => ErrorCode::QuestionNotFound,
        (
            StoreFailure::ContentUnavailable,
            CommandAction::PrepareRound {
                question_id: None, ..
            },
        ) => ErrorCode::NoRemainingQuestions,
        (StoreFailure::SessionInUse, _) => ErrorCode::SessionAlreadyActive,
        (StoreFailure::ContentUnavailable | StoreFailure::Other, _) => ErrorCode::InternalError,
    }
}
