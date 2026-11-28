//! Session commands from the embedding native application use the same worker and receipts.

use super::{
    EngineHandle, Reply,
    wire::{CommandAction, CommandOutcome, ParsedCommand},
};
use crate::Readiness;
use live_quiz_domain::SessionId;
use live_quiz_game_engine::{AbortReason, CommandId, GamePackId, PackVersion, SessionTransition};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NativeSessionError {
    Unavailable,
    PreflightBlocked,
    Rejected(&'static str),
}

impl fmt::Display for NativeSessionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unavailable => f.write_str("session worker unavailable"),
            Self::PreflightBlocked => f.write_str("session preflight is blocked"),
            Self::Rejected(code) => write!(f, "session command rejected: {code}"),
        }
    }
}

impl std::error::Error for NativeSessionError {}

#[derive(Debug, Clone)]
pub struct NativeSessionControl {
    engine: EngineHandle,
    readiness: Readiness,
}

impl NativeSessionControl {
    pub fn new(engine: EngineHandle, readiness: Readiness) -> Self {
        Self { engine, readiness }
    }

    pub async fn start(
        &self,
        command_id: CommandId,
        game_pack_id: GamePackId,
        game_pack_version: PackVersion,
    ) -> Result<(), NativeSessionError> {
        self.submit(
            command_id,
            CommandAction::StartSession {
                game_pack_id,
                game_pack_version,
            },
        )
        .await
    }

    pub async fn abort(
        &self,
        command_id: CommandId,
        session_id: SessionId,
    ) -> Result<(), NativeSessionError> {
        self.submit(
            command_id,
            CommandAction::Session {
                session_id,
                transition: SessionTransition::Abort {
                    reason_code: AbortReason::OperatorRequested,
                },
            },
        )
        .await
    }

    async fn submit(
        &self,
        command_id: CommandId,
        action: CommandAction,
    ) -> Result<(), NativeSessionError> {
        let reply = self
            .engine
            .submit(
                ParsedCommand {
                    command_id,
                    expected_state: None,
                    action,
                },
                Some(self.readiness.clone()),
            )
            .await
            .map_err(|_| NativeSessionError::Unavailable)?;
        match reply {
            Reply::PreflightBlocked => Err(NativeSessionError::PreflightBlocked),
            Reply::Completed { result, .. } => match result.outcome {
                CommandOutcome::Accepted(_) => Ok(()),
                CommandOutcome::Rejected { code, .. } => {
                    Err(NativeSessionError::Rejected(code.code()))
                }
            },
        }
    }
}
