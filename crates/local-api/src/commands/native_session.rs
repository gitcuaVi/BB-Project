//! Session commands from the embedding native application use the same worker and receipts.

use super::{
    EngineHandle, Reply,
    ingress::IngestOutcome,
    utc_text,
    wire::{CommandAction, CommandOutcome, ParsedCommand, RoundAction},
    worker::Request,
};
use crate::Readiness;
use live_quiz_domain::{AnswerText, Platform, RoundId, SessionId};
use live_quiz_game_engine::{
    AbortReason, CommandId, GamePackId, PackVersion, SessionTransition, rounds::RoundView,
};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NativeSessionError {
    Unavailable,
    PreflightBlocked,
    Rejected(&'static str),
}

impl NativeSessionError {
    pub fn code(self) -> &'static str {
        match self {
            Self::Unavailable => "runtime_unavailable",
            Self::PreflightBlocked => "preflight_blocked",
            Self::Rejected(code) => code,
        }
    }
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

    pub async fn prepare_round(
        &self,
        command_id: CommandId,
        session_id: SessionId,
    ) -> Result<(), NativeSessionError> {
        self.submit(
            command_id,
            CommandAction::PrepareRound {
                session_id,
                question_id: None,
            },
        )
        .await
    }

    pub async fn start_round(
        &self,
        command_id: CommandId,
        session_id: SessionId,
        round_id: RoundId,
    ) -> Result<(), NativeSessionError> {
        self.submit(
            command_id,
            CommandAction::Round {
                session_id,
                round_id,
                action: RoundAction::Start,
            },
        )
        .await
    }

    pub async fn close_round(
        &self,
        command_id: CommandId,
        session_id: SessionId,
        round_id: RoundId,
    ) -> Result<(), NativeSessionError> {
        self.submit(
            command_id,
            CommandAction::Round {
                session_id,
                round_id,
                action: RoundAction::Close,
            },
        )
        .await
    }

    pub async fn round(
        &self,
        session_id: SessionId,
        round_id: RoundId,
    ) -> Result<RoundView, NativeSessionError> {
        let (reply, receiver) = tokio::sync::oneshot::channel();
        self.engine
            .request(
                Request::NativeRound {
                    session_id,
                    round_id,
                    reply,
                },
                receiver,
            )
            .await
            .map_err(|_| NativeSessionError::Unavailable)?
            .ok_or(NativeSessionError::Rejected("stale_round"))
    }

    /// Replaying an event for this round uses the same dedup key and payload.
    pub async fn submit_simulator_answer(
        &self,
        session_id: SessionId,
        round_id: RoundId,
        answer: &AnswerText,
    ) -> Result<bool, NativeSessionError> {
        let event = serde_json::json!({
            "schema_version": 1,
            "platform": "simulator",
            "room_id": "sim-room-1",
            "event_id": round_id.as_str(),
            "event_type": "comment",
            "user": { "platform_user_id": "studio-simulator-viewer", "display_name": "Người xem thử" },
            "content": { "text": answer.as_str() },
            "occurred_at": utc_text(0),
            "local_received_at_monotonic_ms": 0,
        });
        match self
            .engine
            .ingest(
                event.to_string().into_bytes(),
                Some(Platform::Simulator),
                Some((session_id, round_id)),
            )
            .await
            .map_err(|_| NativeSessionError::Unavailable)?
        {
            IngestOutcome::Accepted("answer_buffered") => Ok(true),
            IngestOutcome::Duplicate(_) => Ok(false),
            IngestOutcome::Rejected(code) => Err(NativeSessionError::Rejected(code)),
            _ => Err(NativeSessionError::Unavailable),
        }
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
        accepted(reply)
    }
}

pub(super) fn accepted(reply: Reply) -> Result<(), NativeSessionError> {
    match reply {
        Reply::PreflightBlocked => Err(NativeSessionError::PreflightBlocked),
        Reply::Completed { result, .. } => match result.outcome {
            CommandOutcome::Accepted(_) => Ok(()),
            CommandOutcome::Rejected { code, .. } => Err(NativeSessionError::Rejected(code.code())),
        },
    }
}
