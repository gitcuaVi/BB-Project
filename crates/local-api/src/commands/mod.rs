//! 05.03 — Command API: `POST /control/commands` nhận `game-command` v1, trả
//! `game-command-result` v1. Chỉ control role; Engine chạy trên một worker thread duy nhất.
mod http;
mod ingress;
mod mute;
mod mute_http;
mod native_ingress;
mod native_round;
mod native_session;
#[cfg(test)]
mod tests;
mod voice_bridge;
mod wire;
mod worker;

pub(crate) use http::{event_routes, routes};
pub use native_ingress::{NativeEventIngress, NativeIngestOutcome};
pub use native_round::{
    NativeRoundAction, NativeRoundControl, NativeRoundCursor, NativeRoundStatus, NativeStandingRow,
    NativeStandings, NativeVoiceStatus,
};
pub use native_session::{NativeSessionControl, NativeSessionError};
pub(crate) use wire::utc_millis as utc_text;

use crate::sync::StateStream;
use crate::voice::VoicePlayback;
use live_quiz_voice_runtime::SpeechSynthesizer;
use voice_bridge::VoiceBridge;

/// Voice job chưa kết thúc tối đa (một job mỗi vòng; vài vòng chờ khi provider chậm).
const VOICE_QUEUE_CAPACITY: usize = 8;

use crate::{Readiness, auth::LocalAuth};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use ingress::IngestOutcome;
use live_quiz_domain::{Platform, ids::ClockEpochId};
use live_quiz_game_engine::{
    SessionEngine, SessionTime,
    idempotency::EventDedupStore,
    rounds::{RoundError, RoundStore, RoundTiming},
};
use std::{
    fmt,
    sync::{
        Arc, PoisonError,
        mpsc::{SyncSender, TrySendError, sync_channel},
    },
    thread::JoinHandle,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use wire::ParsedCommand;
use worker::{Reply, Request, RuntimeErrorSlot, Worker, WorkerParts};

/// Store mà Engine worker cần: lifecycle/round journal và durable event identity (dedup).
/// SQLite (`LocalDatabase`) implement đủ cả hai.
pub trait EngineStore: RoundStore + EventDedupStore {}
impl<S: RoundStore + EventDedupStore> EngineStore for S {}

/// Phân loại lỗi store cho error code. Store do embedding app cung cấp (ví dụ SQLite), nên app
/// truyền classifier thay vì Local API phụ thuộc adapter persistence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StoreFailure {
    /// Game pack/câu hỏi không sẵn sàng hoặc đã dùng hết.
    ContentUnavailable,
    /// Store phát hiện một phiên khác đang mở.
    SessionInUse,
    /// Mọi lỗi I/O/integrity khác → `internal_error`, không cache.
    Other,
}

/// Nguồn thời gian inject được: monotonic cho timer vòng, UTC chỉ cho audit/`processed_at`.
pub trait RuntimeClock: Send + Sync + 'static {
    fn monotonic_ms(&self) -> u64;
    fn unix_millis(&self) -> u64;
}

/// Monotonic từ `Instant` lúc tạo; UTC từ đồng hồ hệ thống (trước 1970 → 0).
#[derive(Debug)]
pub struct SystemClock {
    origin: Instant,
}
impl Default for SystemClock {
    fn default() -> Self {
        Self {
            origin: Instant::now(),
        }
    }
}
impl RuntimeClock for SystemClock {
    fn monotonic_ms(&self) -> u64 {
        u64::try_from(self.origin.elapsed().as_millis()).unwrap_or(u64::MAX)
    }
    fn unix_millis(&self) -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|elapsed| u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX))
            .unwrap_or(0)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct CommandRuntimeConfig {
    pub timing: RoundTiming,
    /// Chu kỳ poll timer vòng (countdown/deadline/voice timeout).
    pub poll_interval: Duration,
    /// Số command chờ tối đa; đầy → 503, client retry cùng command_id.
    pub queue_capacity: usize,
    /// Thời gian HTTP chờ worker; quá hạn → `command_timeout`, retry nhận `duplicate`.
    pub command_timeout: Duration,
}
impl CommandRuntimeConfig {
    pub fn standard() -> Result<Self, RoundError> {
        Ok(Self {
            timing: RoundTiming::standard()?,
            poll_interval: Duration::from_millis(50),
            queue_capacity: 64,
            command_timeout: Duration::from_secs(5),
        })
    }
}

#[derive(Debug)]
pub enum CommandRuntimeError {
    /// OS CSPRNG không khả dụng để sinh clock epoch.
    Entropy(getrandom::Error),
    Spawn(std::io::Error),
    InvalidConfig,
    /// Worker panic; Engine state không còn tin cậy.
    WorkerPanicked,
    /// Worker đã dừng trước khi nhận yêu cầu shutdown.
    Stopped,
}
impl fmt::Display for CommandRuntimeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Entropy(_) => "command runtime: OS random source unavailable",
            Self::Spawn(_) => "command runtime: cannot spawn engine worker",
            Self::InvalidConfig => "command runtime: invalid configuration",
            Self::WorkerPanicked => "command runtime: engine worker panicked",
            Self::Stopped => "command runtime: engine worker already stopped",
        })
    }
}
impl std::error::Error for CommandRuntimeError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Entropy(source) => Some(source),
            Self::Spawn(source) => Some(source),
            _ => None,
        }
    }
}

/// Handle gửi command tới worker. Clone rẻ; không giữ Engine.
#[derive(Clone)]
pub struct EngineHandle {
    sender: SyncSender<Request>,
    clock: Arc<dyn RuntimeClock>,
    errors: RuntimeErrorSlot,
    command_timeout: Duration,
    fallback_time: SessionTime,
}
impl fmt::Debug for EngineHandle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EngineHandle").finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SubmitError {
    Busy,
    Stopped,
    Timeout,
}

impl EngineHandle {
    async fn mute_state(&self) -> Result<mute::MuteState, SubmitError> {
        let (reply, receiver) = tokio::sync::oneshot::channel();
        self.request(Request::MuteState { reply }, receiver).await
    }
    async fn set_voice_muted(
        &self,
        command: mute::MuteCommand,
    ) -> Result<mute::MuteResult, SubmitError> {
        let (reply, receiver) = tokio::sync::oneshot::channel();
        self.request(Request::SetVoiceMuted { command, reply }, receiver)
            .await
    }
    /// Lỗi runtime gần nhất (poll timer hoặc `internal_error`), để Studio hiển thị health.
    pub fn last_runtime_error(&self) -> Option<String> {
        self.errors
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub(crate) async fn submit(
        &self,
        command: ParsedCommand,
        start_readiness: Option<Readiness>,
    ) -> Result<Reply, SubmitError> {
        let (reply, receiver) = tokio::sync::oneshot::channel();
        self.request(
            Request::Execute {
                command,
                start_readiness,
                reply,
            },
            receiver,
        )
        .await
    }

    /// Gửi một PlatformEvent JSON (≤ 16 KiB) cho Engine ingress và chờ kết quả xử lý.
    pub(crate) async fn ingest(
        &self,
        json: Vec<u8>,
        required_platform: Option<Platform>,
        expected_round: Option<(live_quiz_domain::SessionId, live_quiz_domain::RoundId)>,
    ) -> Result<IngestOutcome, SubmitError> {
        let (reply, receiver) = tokio::sync::oneshot::channel();
        self.request(
            Request::Ingest {
                json,
                required_platform,
                expected_round,
                reply,
            },
            receiver,
        )
        .await
    }

    async fn request<T>(
        &self,
        request: Request,
        receiver: tokio::sync::oneshot::Receiver<T>,
    ) -> Result<T, SubmitError> {
        self.sender.try_send(request).map_err(|error| match error {
            TrySendError::Full(_) => SubmitError::Busy,
            TrySendError::Disconnected(_) => SubmitError::Stopped,
        })?;
        match tokio::time::timeout(self.command_timeout, receiver).await {
            Ok(Ok(reply)) => Ok(reply),
            Ok(Err(_)) => Err(SubmitError::Stopped),
            Err(_) => Err(SubmitError::Timeout),
        }
    }

    pub(crate) fn now_utc(&self) -> SessionTime {
        worker::clamp_utc(self.clock.unix_millis(), self.fallback_time)
    }
}

/// Worker đang chạy. `shutdown` dừng worker và trả lại Engine (để `into_store`/teardown).
pub struct CommandRuntime<S: EngineStore> {
    handle: EngineHandle,
    thread: JoinHandle<SessionEngine<S>>,
    stream: StateStream,
    voice_queue: Option<voice_bridge::SharedQueue>,
}
impl<S: EngineStore> fmt::Debug for CommandRuntime<S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CommandRuntime").finish_non_exhaustive()
    }
}
impl<S> CommandRuntime<S>
where
    S: EngineStore + Send + 'static,
{
    /// Chuyển quyền sở hữu Engine sang worker thread riêng. Engine phải đã `open`/`restore`;
    /// worker không tự continue/terminate recovery.
    pub fn spawn(
        engine: SessionEngine<S>,
        classify: fn(&S::Error) -> StoreFailure,
        clock: Arc<dyn RuntimeClock>,
        config: CommandRuntimeConfig,
    ) -> Result<Self, CommandRuntimeError> {
        Self::spawn_inner(engine, classify, clock, config, None)
    }

    /// Như `spawn` và bật Voice Runtime (10.04b): tạo job khi vòng vào announcing, provider
    /// chạy trên thread riêng, `voice_playback` cấp port cho route `/voice/*`.
    pub fn spawn_with_voice(
        engine: SessionEngine<S>,
        classify: fn(&S::Error) -> StoreFailure,
        clock: Arc<dyn RuntimeClock>,
        config: CommandRuntimeConfig,
        synthesizer: Arc<dyn SpeechSynthesizer>,
    ) -> Result<Self, CommandRuntimeError> {
        Self::spawn_inner(engine, classify, clock, config, Some(synthesizer))
    }

    fn spawn_inner(
        engine: SessionEngine<S>,
        classify: fn(&S::Error) -> StoreFailure,
        clock: Arc<dyn RuntimeClock>,
        config: CommandRuntimeConfig,
        synthesizer: Option<Arc<dyn SpeechSynthesizer>>,
    ) -> Result<Self, CommandRuntimeError> {
        if config.queue_capacity == 0 || config.poll_interval.is_zero() {
            return Err(CommandRuntimeError::InvalidConfig);
        }
        let mut entropy = [0u8; 12];
        getrandom::fill(&mut entropy).map_err(CommandRuntimeError::Entropy)?;
        let epoch = ClockEpochId::new(format!("local-api-{}", URL_SAFE_NO_PAD.encode(entropy)))
            .map_err(|_| CommandRuntimeError::InvalidConfig)?;
        let fallback_time =
            SessionTime::from_unix_millis(0).map_err(|_| CommandRuntimeError::InvalidConfig)?;
        let errors = RuntimeErrorSlot::default();
        // Stream dùng cùng clock với Engine để server_monotonic_ms khớp timer trong view.
        let stream = StateStream::new(clock.clone()).map_err(CommandRuntimeError::Entropy)?;
        let (sender, receiver) = sync_channel(config.queue_capacity);
        let voice = synthesizer
            .map(|synthesizer| {
                VoiceBridge::spawn(synthesizer, sender.clone(), VOICE_QUEUE_CAPACITY)
            })
            .transpose()
            .map_err(CommandRuntimeError::Spawn)?;
        let voice_queue = voice.as_ref().map(|bridge| bridge.queue.clone());
        let worker = Worker::new(
            WorkerParts {
                engine,
                classify,
                clock: clock.clone(),
                epoch,
                errors: errors.clone(),
                fallback_time,
                stream: stream.clone(),
                voice,
            },
            &config,
        );
        let poll_interval = config.poll_interval;
        let thread = std::thread::Builder::new()
            .name("game-engine".into())
            .spawn(move || worker.run(receiver, poll_interval))
            .map_err(CommandRuntimeError::Spawn)?;
        Ok(Self {
            handle: EngineHandle {
                sender,
                clock,
                errors,
                command_timeout: config.command_timeout,
                fallback_time,
            },
            thread,
            stream,
            voice_queue,
        })
    }

    /// Port voice cho `RuntimeServices.voice`; `None` khi runtime không bật voice.
    pub fn voice_playback(&self, auth: LocalAuth) -> Option<VoicePlayback> {
        let queue = self.voice_queue.clone()?;
        Some(VoicePlayback::new(
            Arc::new(auth),
            Arc::new(voice_bridge::QueueArtifacts { queue }),
            Arc::new(voice_bridge::WorkerAcks {
                sender: self.handle.sender.clone(),
            }),
        ))
    }

    /// State stream do worker này publish; dùng cho `StateSyncApi`.
    pub fn state_stream(&self) -> StateStream {
        self.stream.clone()
    }

    pub fn handle(&self) -> EngineHandle {
        self.handle.clone()
    }

    /// Blocking: gọi ngoài async executor. Command đang chờ trong queue trước Shutdown vẫn được
    /// xử lý; command gửi sau đó nhận 503.
    pub fn shutdown(self) -> Result<SessionEngine<S>, CommandRuntimeError> {
        self.handle
            .sender
            .send(Request::Shutdown)
            .map_err(|_| CommandRuntimeError::Stopped)?;
        self.thread
            .join()
            .map_err(|_| CommandRuntimeError::WorkerPanicked)
    }
}

/// Cấu hình route command: cần cả auth (control role) và Engine worker.
#[derive(Debug, Clone)]
pub struct CommandApi {
    auth: LocalAuth,
    engine: EngineHandle,
    start_readiness: Option<Readiness>,
}
impl CommandApi {
    pub fn new(auth: LocalAuth, engine: EngineHandle) -> Self {
        Self {
            auth,
            engine,
            start_readiness: None,
        }
    }

    /// Require application readiness for new StartSession commands. The same flag serves `/ready`.
    pub fn with_start_readiness(mut self, readiness: Readiness) -> Self {
        self.start_readiness = Some(readiness);
        self
    }

    pub(crate) fn start_readiness(&self) -> Option<Readiness> {
        self.start_readiness.clone()
    }
}

/// `POST /control/events`: nạp PlatformEvent giả (simulator/dev) qua cùng Engine worker.
/// Chỉ bật khi app chủ động cấu hình; connector production chạy in-process, không qua HTTP.
#[derive(Debug, Clone)]
pub struct EventIngressApi {
    auth: LocalAuth,
    engine: EngineHandle,
    required_platform: Option<Platform>,
}
impl EventIngressApi {
    pub fn new(auth: LocalAuth, engine: EngineHandle) -> Self {
        Self {
            auth,
            engine,
            required_platform: None,
        }
    }

    /// Studio's isolated simulator profile admits synthetic-platform events only.
    pub fn simulator_only(auth: LocalAuth, engine: EngineHandle) -> Self {
        Self {
            auth,
            engine,
            required_platform: Some(Platform::Simulator),
        }
    }
}
