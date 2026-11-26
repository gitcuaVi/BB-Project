use crate::{
    AbortReason, CommandId, GamePackId, PackVersion, SessionError, SessionSnapshot, SessionState,
    SessionTime,
};
use live_quiz_domain::SessionId;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "command_type", rename_all = "snake_case", deny_unknown_fields)]
pub enum SessionCommand {
    Start {
        command_id: CommandId,
        game_pack_id: GamePackId,
        game_pack_version: PackVersion,
    },
    Transition {
        command_id: CommandId,
        session_id: SessionId,
        expected_state: Option<SessionState>,
        transition: SessionTransition,
    },
}
impl SessionCommand {
    pub fn command_id(&self) -> &CommandId {
        match self {
            Self::Start { command_id, .. } | Self::Transition { command_id, .. } => command_id,
        }
    }
    pub fn event_kind(&self) -> SessionEventKind {
        match self {
            Self::Start { .. } => SessionEventKind::SessionStarted,
            Self::Transition { transition, .. } => match transition {
                SessionTransition::Pause => SessionEventKind::SessionPaused,
                SessionTransition::Resume => SessionEventKind::SessionResumed,
                SessionTransition::Complete => SessionEventKind::SessionCompleted,
                SessionTransition::Abort { .. } => SessionEventKind::SessionAborted,
            },
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum SessionTransition {
    Pause,
    Resume,
    Complete,
    Abort { reason_code: AbortReason },
}
impl SessionTransition {
    pub fn target(self, state: SessionState) -> Result<SessionState, SessionError> {
        match (state, self) {
            (SessionState::Active, Self::Pause) => Ok(SessionState::Paused),
            (SessionState::Paused, Self::Resume) => Ok(SessionState::Active),
            (SessionState::Active | SessionState::Paused, Self::Complete) => {
                Ok(SessionState::Completed)
            }
            (SessionState::Active | SessionState::Paused, Self::Abort { .. }) => {
                Ok(SessionState::Aborted)
            }
            _ => Err(SessionError::InvalidTransition { state }),
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionEventKind {
    SessionStarted,
    SessionPaused,
    SessionResumed,
    SessionCompleted,
    SessionAborted,
}
impl SessionEventKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::SessionStarted => "session_started",
            Self::SessionPaused => "session_paused",
            Self::SessionResumed => "session_resumed",
            Self::SessionCompleted => "session_completed",
            Self::SessionAborted => "session_aborted",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SessionEvent {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) round_stop: Option<crate::rounds::RoundEvent>,
    pub(crate) schema_version: u32,
    pub(crate) command: SessionCommand,
    pub(crate) event_kind: SessionEventKind,
    pub(crate) occurred_at: SessionTime,
    pub(crate) snapshot: SessionSnapshot,
}
impl SessionEvent {
    pub fn command(&self) -> &SessionCommand {
        &self.command
    }
    pub fn kind(&self) -> SessionEventKind {
        self.event_kind
    }
    pub fn occurred_at(&self) -> SessionTime {
        self.occurred_at
    }
    pub fn snapshot(&self) -> &SessionSnapshot {
        &self.snapshot
    }
    pub fn round_stop(&self) -> Option<&crate::rounds::RoundEvent> {
        self.round_stop.as_ref()
    }
    /// Validates ordered replay without consulting current cache readiness or changing state.
    pub fn validate_after(&self, previous: Option<&SessionSnapshot>) -> Result<(), SessionError> {
        self.snapshot.validate()?;
        if self.schema_version != 1 || self.command.event_kind() != self.event_kind {
            return Err(SessionError::InvalidEvent);
        }
        let after = &self.snapshot;
        match (&self.command, previous) {
            (
                SessionCommand::Start {
                    command_id,
                    game_pack_id,
                    game_pack_version,
                },
                None,
            ) => {
                if after.session_id.as_str() != command_id.as_str()
                    || after.game_pack.game_pack_id() != game_pack_id
                    || after.game_pack.version() != game_pack_version
                    || after.state() != SessionState::Active
                    || after.revision.get() != 1
                    || after.started_at != self.occurred_at
                    || !after.leaderboard.participants.is_empty()
                    || after.round_sequence.get() != 0
                    || self.round_stop.is_some()
                {
                    return Err(SessionError::InvalidEvent);
                }
            }
            (
                SessionCommand::Transition {
                    session_id,
                    expected_state,
                    transition,
                    ..
                },
                Some(before),
            ) => {
                if session_id != before.session_id()
                    || (expected_state.is_some() && *expected_state != Some(before.state()))
                    || after.session_id != before.session_id
                    || after.game_pack != before.game_pack
                    || after.started_at != before.started_at
                    || after.revision != before.revision.next()?
                    || after.state() != transition.target(before.state())?
                    || after.round_sequence < before.round_sequence
                {
                    return Err(SessionError::InvalidEvent);
                }
                let after_participants = after.leaderboard.participants_by_key();
                for participant in &before.leaderboard.participants {
                    if !after_participants
                        .get(&participant.participant.key())
                        .is_some_and(|current| current.join_order == participant.join_order)
                    {
                        return Err(SessionError::InvalidEvent);
                    }
                }
            }
            _ => return Err(SessionError::InvalidEvent),
        }
        let ended = after.state().is_terminal().then_some(self.occurred_at);
        if let Some(stop) = &self.round_stop {
            if !matches!(
                self.command,
                SessionCommand::Transition {
                    transition: SessionTransition::Abort { .. },
                    ..
                }
            ) || stop.checkpoint().session_id() != after.session_id()
                || stop.checkpoint().sequence() != after.round_sequence
                || !matches!(stop.cause(),crate::rounds::RoundCause::SessionAborted{command_id} if command_id==self.command.command_id())
            {
                return Err(SessionError::InvalidEvent);
            }
        }
        if after.ended_at != ended {
            return Err(SessionError::InvalidEvent);
        }
        Ok(())
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionOutcome {
    pub event: SessionEvent,
    pub was_replayed: bool,
}
