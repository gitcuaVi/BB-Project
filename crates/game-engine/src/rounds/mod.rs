mod checkpoint;
mod commands;
mod event;
mod runtime;
mod view;

pub use checkpoint::{RoundCheckpoint, RoundTiming};
pub use event::{
    RoundCause, RoundCommand, RoundEvent, RoundEventKind, RoundOutcome, VoiceCompletion,
};
pub use view::{QuestionView, RoundView};

use crate::{CommandId, SessionSnapshot};
use live_quiz_domain::ids::ClockEpochId;
use live_quiz_domain::repository::RoundSettlement;
use live_quiz_domain::{MonotonicMs, Question, QuestionId};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoundClock {
    pub epoch: ClockEpochId,
    pub now: MonotonicMs,
}

pub trait RoundStore: crate::SessionStore {
    fn find_round_command(&mut self, id: &CommandId) -> Result<Option<RoundEvent>, Self::Error>;
    fn load_round_question(
        &mut self,
        session: &SessionSnapshot,
        requested: Option<&QuestionId>,
    ) -> Result<Question, Self::Error>;
    fn commit_round_event(
        &mut self,
        event: &RoundEvent,
        settlement: Option<&RoundSettlement>,
    ) -> Result<RoundOutcome, Self::Error>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RoundError {
    NoRound,
    WrongRound,
    WrongSession,
    NotActive,
    InvalidState,
    InvalidCheckpoint,
    InvalidEvent,
    ClockEpochMismatch,
    ClockWentBack,
    RecoveryRequired,
    BufferFull,
    EventConflict,
    OutsideWindow,
    CommandConflict,
    ExpectedStateMismatch,
    RoundInProgress,
    QuestionsExhausted,
    InvalidTiming,
    Validation(live_quiz_domain::ValidationError),
    Scoring(live_quiz_domain::scoring::ScoringError),
    Leaderboard(live_quiz_domain::leaderboard::LeaderboardError),
}
impl std::fmt::Display for RoundError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "round operation rejected: {self:?}")
    }
}
impl std::error::Error for RoundError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Validation(e) => Some(e),
            Self::Scoring(e) => Some(e),
            Self::Leaderboard(e) => Some(e),
            _ => None,
        }
    }
}
impl From<live_quiz_domain::ValidationError> for RoundError {
    fn from(e: live_quiz_domain::ValidationError) -> Self {
        Self::Validation(e)
    }
}
impl From<live_quiz_domain::scoring::ScoringError> for RoundError {
    fn from(e: live_quiz_domain::scoring::ScoringError) -> Self {
        Self::Scoring(e)
    }
}
impl From<live_quiz_domain::leaderboard::LeaderboardError> for RoundError {
    fn from(e: live_quiz_domain::leaderboard::LeaderboardError) -> Self {
        Self::Leaderboard(e)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnswerAdmission {
    Buffered,
    AlreadyBuffered,
}

#[derive(Default)]
pub(crate) struct RoundRuntime {
    pub(crate) checkpoint: Option<RoundCheckpoint>,
    pub(crate) answers: Vec<live_quiz_domain::AnswerEvent>,
    pub(crate) recovery_required: bool,
}
impl std::fmt::Debug for RoundRuntime {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RoundRuntime")
            .field("round_id", &self.checkpoint.as_ref().map(|r| r.round_id()))
            .field("buffered_answers", &self.answers.len())
            .field("recovery_required", &self.recovery_required)
            .finish()
    }
}
