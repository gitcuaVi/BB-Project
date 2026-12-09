//! Native operator controls share the Engine worker and its durable command receipts.

use super::{
    EngineHandle, EngineStore,
    native_session::{NativeSessionError, accepted},
    wire::{CommandAction, GameState, ParsedCommand, RoundAction, VoiceAction},
    worker::{Request, Worker},
};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use live_quiz_domain::{Leaderboard, RoundState, SessionId, recovery::EventSequence};
use live_quiz_game_engine::{CommandId, SessionState};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NativeRoundCursor {
    session_id: SessionId,
    session_revision: EventSequence,
    round_sequence: EventSequence,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NativeRoundAction {
    Prepare,
    Start,
    Close,
    Skip,
    ReplayVoice,
    CancelVoice,
}

/// Trạng thái voice của runtime; `mute_revision` bảo vệ emergency stop khỏi thao tác cũ.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct NativeVoiceStatus {
    pub available: bool,
    pub is_muted: bool,
    pub mute_revision: u64,
}

/// Số dòng leaderboard hiển thị trong panel điều khiển của Studio.
pub const NATIVE_STANDINGS_LIMIT: usize = 10;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NativeStandingRow {
    pub rank: u32,
    pub display_name: String,
    pub total_score: u32,
    pub correct_answers_count: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct NativeStandings {
    pub participants_count: u32,
    pub ranked_participants_count: u32,
    pub top: Vec<NativeStandingRow>,
}

#[derive(Debug, Serialize)]
pub struct NativeRoundStatus {
    pub cursor: NativeRoundCursor,
    pub session_state: SessionState,
    pub round_state: RoundState,
    pub needs_recovery: bool,
    pub actions: Vec<NativeRoundAction>,
    pub standings: NativeStandings,
    pub voice: NativeVoiceStatus,
}

#[derive(Clone, Copy)]
enum Target {
    Round(RoundAction),
    Voice(VoiceAction),
}

fn native_standings(board: &Leaderboard) -> NativeStandings {
    let participants_count = u32::try_from(board.participants_count()).unwrap_or(u32::MAX);
    // `top` chỉ lỗi khi leaderboard vi phạm invariant contract; Engine đã validate khi restore,
    // nên trạng thái hợp lệ luôn có kết quả. Lỗi hiếm gặp hiển thị như chưa có xếp hạng.
    let Ok(view) = board.top(NATIVE_STANDINGS_LIMIT) else {
        return NativeStandings {
            participants_count,
            ..NativeStandings::default()
        };
    };
    NativeStandings {
        participants_count,
        ranked_participants_count: view.ranked_participants_count().get(),
        top: view
            .entries()
            .iter()
            .map(|entry| {
                let standing = entry.standing();
                NativeStandingRow {
                    rank: entry.rank().get(),
                    display_name: entry.participant().display_name().as_str().to_owned(),
                    total_score: standing.total_score.get(),
                    correct_answers_count: standing.correct_answers_count.get(),
                }
            })
            .collect(),
    }
}

fn random_token() -> Result<String, NativeSessionError> {
    let mut entropy = [0; 16];
    getrandom::fill(&mut entropy).map_err(|_| NativeSessionError::Unavailable)?;
    Ok(URL_SAFE_NO_PAD.encode(entropy))
}

#[derive(Debug, Clone)]
pub struct NativeRoundControl(EngineHandle);

impl NativeRoundControl {
    pub fn new(engine: EngineHandle) -> Self {
        Self(engine)
    }

    pub async fn status(&self) -> Result<Option<NativeRoundStatus>, NativeSessionError> {
        let (reply, receiver) = tokio::sync::oneshot::channel();
        self.0
            .request(Request::RoundControlStatus { reply }, receiver)
            .await
            .map_err(|_| NativeSessionError::Unavailable)
    }

    /// Emergency stop/unmute. Cùng receipt và revision guard với `/control/voice-mute`.
    pub async fn set_voice_muted(
        &self,
        expected_revision: u64,
        is_muted: bool,
    ) -> Result<(), NativeSessionError> {
        let command_id = CommandId::new(format!("studio-mute-{}", random_token()?))
            .map_err(|_| NativeSessionError::Unavailable)?;
        let (reply, receiver) = tokio::sync::oneshot::channel();
        self.0
            .request(
                Request::NativeSetVoiceMuted {
                    command_id,
                    expected_revision,
                    is_muted,
                    reply,
                },
                receiver,
            )
            .await
            .map_err(|_| NativeSessionError::Unavailable)?
    }

    pub async fn apply(
        &self,
        cursor: NativeRoundCursor,
        action: NativeRoundAction,
    ) -> Result<(), NativeSessionError> {
        let command_id = CommandId::new(format!("studio-round-{}", random_token()?))
            .map_err(|_| NativeSessionError::Unavailable)?;
        let (reply, receiver) = tokio::sync::oneshot::channel();
        self.0
            .request(
                Request::RoundControlApply {
                    cursor,
                    action,
                    command_id,
                    reply,
                },
                receiver,
            )
            .await
            .map_err(|_| NativeSessionError::Unavailable)?
    }
}

impl<S: EngineStore> Worker<S> {
    fn round_has_result(&self) -> bool {
        matches!(self.engine.round_view(), Ok(Some(round)) if round.result.is_some())
    }

    /// Mute là cài đặt runtime, không đổi game state nên không đi qua cursor vòng.
    pub(super) fn apply_native_voice_mute(
        &mut self,
        command_id: CommandId,
        expected_revision: u64,
        is_muted: bool,
    ) -> Result<(), NativeSessionError> {
        let command = self
            .mute
            .native_command(command_id, expected_revision, is_muted);
        if self.mute.apply(command).is_accepted() {
            Ok(())
        } else {
            Err(NativeSessionError::Rejected("voice_mute_changed"))
        }
    }

    pub(super) fn round_control_status(&self) -> Option<NativeRoundStatus> {
        let session = self
            .engine
            .session_view()
            .filter(|session| !session.state.is_terminal())?;
        let (round_state, _) = self.engine.round_control_state();
        let needs_recovery = self.engine.needs_round_recovery();
        let mute = self.mute.state();
        let voice = NativeVoiceStatus {
            available: self.voice.is_some(),
            is_muted: mute.is_muted,
            mute_revision: mute.revision(),
        };
        let actions = if session.state != SessionState::Active {
            vec![]
        } else {
            match (round_state, needs_recovery) {
                (RoundState::Idle, false) => vec![NativeRoundAction::Prepare],
                (RoundState::ShowingResult, false) if voice.available && !voice.is_muted => {
                    let mut actions = vec![NativeRoundAction::Prepare];
                    if self.round_has_result() {
                        actions.push(NativeRoundAction::ReplayVoice);
                    }
                    actions
                }
                (RoundState::ShowingResult, false) => vec![NativeRoundAction::Prepare],
                (RoundState::Announcing, false) => vec![NativeRoundAction::CancelVoice],
                (RoundState::Preparing, false) => {
                    vec![NativeRoundAction::Start, NativeRoundAction::Skip]
                }
                (RoundState::AcceptingAnswers, false) => {
                    vec![NativeRoundAction::Close, NativeRoundAction::Skip]
                }
                (
                    RoundState::Preparing
                    | RoundState::Countdown
                    | RoundState::AcceptingAnswers
                    | RoundState::Scoring,
                    _,
                ) => vec![NativeRoundAction::Skip],
                (RoundState::Announcing, true)
                | (RoundState::Idle | RoundState::ShowingResult, true) => vec![],
            }
        };
        Some(NativeRoundStatus {
            voice,
            cursor: NativeRoundCursor {
                session_id: session.session_id.clone(),
                session_revision: session.revision,
                round_sequence: session.round_sequence,
            },
            session_state: session.state,
            round_state,
            needs_recovery,
            actions,
            standings: native_standings(session.leaderboard),
        })
    }

    pub(super) fn apply_round_control(
        &mut self,
        cursor: NativeRoundCursor,
        action: NativeRoundAction,
        command_id: CommandId,
    ) -> Result<(), NativeSessionError> {
        let status = self
            .round_control_status()
            .filter(|status| status.cursor == cursor)
            .ok_or(NativeSessionError::Rejected("round_control_changed"))?;
        if !status.actions.contains(&action) {
            return Err(NativeSessionError::Rejected("invalid_transition"));
        }
        let session_id = cursor.session_id;
        let target = match action {
            NativeRoundAction::Prepare => None,
            NativeRoundAction::Start => Some(Target::Round(RoundAction::Start)),
            NativeRoundAction::Close => Some(Target::Round(RoundAction::Close)),
            NativeRoundAction::Skip => Some(Target::Round(RoundAction::Skip)),
            NativeRoundAction::ReplayVoice => Some(Target::Voice(VoiceAction::Replay)),
            NativeRoundAction::CancelVoice => Some(Target::Voice(VoiceAction::Cancel)),
        };
        let action = match target {
            None => CommandAction::PrepareRound {
                session_id,
                question_id: None,
            },
            Some(target) => {
                let (_, round_id) = self.engine.round_control_state();
                let round_id = round_id
                    .cloned()
                    .ok_or(NativeSessionError::Rejected("round_control_changed"))?;
                match target {
                    Target::Round(action) => CommandAction::Round {
                        session_id,
                        round_id,
                        action,
                    },
                    Target::Voice(action) => CommandAction::Voice {
                        session_id,
                        round_id,
                        action,
                    },
                }
            }
        };
        accepted(self.execute(
            ParsedCommand {
                command_id,
                expected_state: Some(GameState {
                    session_state: status.session_state,
                    round_state: status.round_state,
                }),
                action,
            },
            None,
        ))
    }
}
