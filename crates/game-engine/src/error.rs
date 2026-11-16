use crate::SessionState;
use live_quiz_domain::ValidationError;
use live_quiz_domain::leaderboard::LeaderboardError;
use std::{error::Error, fmt};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionError {
    NoSession,
    SessionInUse,
    SessionMismatch,
    ExpectedStateMismatch,
    InvalidTransition { state: SessionState },
    CommandConflict,
    ParticipantLimit,
    InvalidSnapshot,
    InvalidEvent,
    Validation(ValidationError),
    Leaderboard(LeaderboardError),
}
impl fmt::Display for SessionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Validation(source) => write!(f, "invalid session value: {source}"),
            Self::Leaderboard(source) => write!(f, "invalid session leaderboard: {source}"),
            _ => write!(f, "session operation rejected: {}", self.code()),
        }
    }
}
impl SessionError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::NoSession => "no_session",
            Self::SessionInUse => "session_in_use",
            Self::SessionMismatch => "session_mismatch",
            Self::ExpectedStateMismatch => "expected_state_mismatch",
            Self::InvalidTransition { .. } => "invalid_transition",
            Self::CommandConflict => "command_conflict",
            Self::ParticipantLimit => "participant_limit",
            Self::InvalidSnapshot => "invalid_session_snapshot",
            Self::InvalidEvent => "invalid_session_event",
            Self::Validation(_) => "validation",
            Self::Leaderboard(_) => "invalid_leaderboard",
        }
    }
}
impl Error for SessionError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Validation(source) => Some(source),
            Self::Leaderboard(source) => Some(source),
            _ => None,
        }
    }
}
impl From<ValidationError> for SessionError {
    fn from(value: ValidationError) -> Self {
        Self::Validation(value)
    }
}
impl From<LeaderboardError> for SessionError {
    fn from(value: LeaderboardError) -> Self {
        Self::Leaderboard(value)
    }
}

#[derive(Debug)]
pub enum EngineError<E> {
    Round(crate::rounds::RoundError),
    Session(SessionError),
    Store(E),
}
impl<E: Error> fmt::Display for EngineError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Round(source) => write!(f, "{source}"),
            Self::Session(source) => write!(f, "{source}"),
            Self::Store(source) => write!(f, "persist session lifecycle: {source}"),
        }
    }
}
impl<E: Error + 'static> Error for EngineError<E> {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Round(source) => Some(source),
            Self::Session(source) => Some(source),
            Self::Store(source) => Some(source),
        }
    }
}
impl<E> From<SessionError> for EngineError<E> {
    fn from(value: SessionError) -> Self {
        Self::Session(value)
    }
}
impl<E> From<crate::rounds::RoundError> for EngineError<E> {
    fn from(value: crate::rounds::RoundError) -> Self {
        Self::Round(value)
    }
}
