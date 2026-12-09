//! Native operator controls share the Engine worker and its durable command receipts.

use super::{
    EngineHandle, EngineStore,
    native_session::{NativeSessionError, accepted},
    wire::{CommandAction, GameState, ParsedCommand, RoundAction},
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

    pub async fn apply(
        &self,
        cursor: NativeRoundCursor,
        action: NativeRoundAction,
    ) -> Result<(), NativeSessionError> {
        let mut entropy = [0; 16];
        getrandom::fill(&mut entropy).map_err(|_| NativeSessionError::Unavailable)?;
        let command_id =
            CommandId::new(format!("studio-round-{}", URL_SAFE_NO_PAD.encode(entropy)))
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
    pub(super) fn round_control_status(&self) -> Option<NativeRoundStatus> {
        let session = self
            .engine
            .session_view()
            .filter(|session| !session.state.is_terminal())?;
        let (round_state, _) = self.engine.round_control_state();
        let needs_recovery = self.engine.needs_round_recovery();
        let actions = if session.state != SessionState::Active {
            vec![]
        } else {
            match (round_state, needs_recovery) {
                (RoundState::Idle | RoundState::ShowingResult, false) => {
                    vec![NativeRoundAction::Prepare]
                }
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
                (RoundState::Announcing, _)
                | (RoundState::Idle | RoundState::ShowingResult, true) => vec![],
            }
        };
        Some(NativeRoundStatus {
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
        let round_action = match action {
            NativeRoundAction::Prepare => None,
            NativeRoundAction::Start => Some(RoundAction::Start),
            NativeRoundAction::Close => Some(RoundAction::Close),
            NativeRoundAction::Skip => Some(RoundAction::Skip),
        };
        let action = match round_action {
            None => CommandAction::PrepareRound {
                session_id,
                question_id: None,
            },
            Some(action) => {
                let (_, round_id) = self.engine.round_control_state();
                let round_id = round_id
                    .cloned()
                    .ok_or(NativeSessionError::Rejected("round_control_changed"))?;
                CommandAction::Round {
                    session_id,
                    round_id,
                    action,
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
