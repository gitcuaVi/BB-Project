use super::{RoundCheckpoint, RoundError};
use crate::CommandId;
use live_quiz_domain::{QuestionId, RoundId, RoundState, SessionId};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum RoundCommand {
    Prepare {
        command_id: CommandId,
        session_id: SessionId,
        question_id: Option<QuestionId>,
    },
    Start {
        command_id: CommandId,
        session_id: SessionId,
        round_id: RoundId,
    },
    Close {
        command_id: CommandId,
        session_id: SessionId,
        round_id: RoundId,
    },
    Skip {
        command_id: CommandId,
        session_id: SessionId,
        round_id: RoundId,
    },
    CancelVoice {
        command_id: CommandId,
        session_id: SessionId,
        round_id: RoundId,
    },
    ReplayVoice {
        command_id: CommandId,
        session_id: SessionId,
        round_id: RoundId,
    },
}
impl RoundCommand {
    pub fn command_id(&self) -> &CommandId {
        match self {
            Self::Prepare { command_id, .. }
            | Self::Start { command_id, .. }
            | Self::Close { command_id, .. }
            | Self::Skip { command_id, .. }
            | Self::CancelVoice { command_id, .. }
            | Self::ReplayVoice { command_id, .. } => command_id,
        }
    }
    pub fn session_id(&self) -> &SessionId {
        match self {
            Self::Prepare { session_id, .. }
            | Self::Start { session_id, .. }
            | Self::Close { session_id, .. }
            | Self::Skip { session_id, .. }
            | Self::CancelVoice { session_id, .. }
            | Self::ReplayVoice { session_id, .. } => session_id,
        }
    }
    pub fn round_id(&self) -> Option<&RoundId> {
        match self {
            Self::Prepare { .. } => None,
            Self::Start { round_id, .. }
            | Self::Close { round_id, .. }
            | Self::Skip { round_id, .. }
            | Self::CancelVoice { round_id, .. }
            | Self::ReplayVoice { round_id, .. } => Some(round_id),
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VoiceCompletion {
    Queued,
    Completed,
    Failed,
    Cancelled,
    TimedOut,
}
impl VoiceCompletion {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Completed => "completed",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
            Self::TimedOut => "timed_out",
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "cause", rename_all = "snake_case", deny_unknown_fields)]
pub enum RoundCause {
    Command {
        command: RoundCommand,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        expected_state: Option<RoundState>,
    },
    CountdownElapsed,
    DeadlineElapsed,
    Scored,
    Voice {
        voice_job_id: RoundId,
        status: VoiceCompletion,
    },
    SessionAborted {
        command_id: CommandId,
    },
    RecoveryContinued {
        command_id: CommandId,
    },
}
impl RoundCause {
    pub fn command_id(&self) -> Option<&CommandId> {
        match self {
            Self::Command { command, .. } => Some(command.command_id()),
            Self::SessionAborted { command_id } => Some(command_id),
            Self::RecoveryContinued { command_id } => Some(command_id),
            _ => None,
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoundEventKind {
    RoundPrepared,
    RoundStarted,
    AnswersOpened,
    AnswersClosed,
    RoundScored,
    VoiceFinished,
    VoiceReplayed,
    RoundSkipped,
    RoundStopped,
}
impl RoundEventKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::RoundPrepared => "round_prepared",
            Self::RoundStarted => "round_started",
            Self::AnswersOpened => "answers_opened",
            Self::AnswersClosed => "answers_closed",
            Self::RoundScored => "round_scored",
            Self::VoiceFinished => "voice_finished",
            Self::VoiceReplayed => "voice_replayed",
            Self::RoundSkipped => "round_skipped",
            Self::RoundStopped => "round_stopped",
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoundEvent {
    pub(crate) schema_version: u32,
    pub(crate) kind: RoundEventKind,
    pub(crate) cause: RoundCause,
    pub(crate) checkpoint: RoundCheckpoint,
}
impl RoundEvent {
    pub fn checkpoint(&self) -> &RoundCheckpoint {
        &self.checkpoint
    }
    pub fn kind(&self) -> RoundEventKind {
        self.kind
    }
    pub fn cause(&self) -> &RoundCause {
        &self.cause
    }
    pub fn validate_after(&self, previous: Option<&RoundCheckpoint>) -> Result<(), RoundError> {
        use RoundEventKind as K;
        use RoundState as S;
        self.checkpoint.validate()?;
        let after = &self.checkpoint;
        if let RoundCause::Command {
            expected_state: Some(expected),
            ..
        } = &self.cause
        {
            if *expected != previous.map(|r| r.state()).unwrap_or(RoundState::Idle) {
                return Err(RoundError::ExpectedStateMismatch);
            }
        }
        if self.schema_version != 1 {
            return Err(RoundError::InvalidEvent);
        }
        let next = previous
            .map(|p| p.sequence)
            .unwrap_or(live_quiz_domain::recovery::EventSequence::ZERO)
            .next()?;
        if after.sequence != next {
            return Err(RoundError::InvalidEvent);
        }
        if let Some(before) = previous {
            if after.session_id != before.session_id
                || after.package_id != before.package_id
                || after.session_revision < before.session_revision
            {
                return Err(RoundError::InvalidEvent);
            }
        }
        if self.kind == K::RoundPrepared {
            let RoundCause::Command {
                command:
                    RoundCommand::Prepare {
                        command_id,
                        session_id,
                        question_id,
                    },
                ..
            } = &self.cause
            else {
                return Err(RoundError::InvalidEvent);
            };
            if after.state != S::Preparing
                || after.round_id.as_str() != command_id.as_str()
                || &after.session_id != session_id
                || question_id
                    .as_ref()
                    .is_some_and(|id| id != after.question.id())
                || after.round_number != previous.map(|p| p.round_number + 1).unwrap_or(1)
                || previous.is_some_and(|p| !p.is_finished())
            {
                return Err(RoundError::InvalidEvent);
            }
        } else {
            let before = previous.ok_or(RoundError::InvalidEvent)?;
            let replaying = self.kind == K::VoiceReplayed;
            if after.round_id != before.round_id
                || after.round_number != before.round_number
                || after.question != before.question
                || (!replaying && after.epoch != before.epoch)
                || after.timing != before.timing
                || (after.epoch == before.epoch && after.last_monotonic < before.last_monotonic)
                || (!replaying && after.replay_voice_job_id != before.replay_voice_job_id)
            {
                return Err(RoundError::InvalidEvent);
            }
            let valid = match (&self.cause, self.kind, before.state, after.state) {
                (
                    RoundCause::Command {
                        command: RoundCommand::ReplayVoice { command_id, .. },
                        ..
                    },
                    K::VoiceReplayed,
                    S::ShowingResult,
                    S::Announcing,
                ) => {
                    after
                        .replay_voice_job_id
                        .as_ref()
                        .is_some_and(|id| id.as_str() == command_id.as_str())
                        && after.voice_job_id() != before.voice_job_id()
                        && after.voice_status == Some(VoiceCompletion::Queued)
                        && after.voice_deadline
                            == Some(
                                after
                                    .last_monotonic
                                    .checked_add(after.timing.voice_timeout_ms)
                                    .ok_or(RoundError::InvalidTiming)?,
                            )
                }
                (
                    RoundCause::Command {
                        command: RoundCommand::Start { .. },
                        ..
                    },
                    K::RoundStarted,
                    S::Preparing,
                    S::Countdown,
                ) => true,
                (
                    RoundCause::CountdownElapsed,
                    K::AnswersOpened,
                    S::Countdown,
                    S::AcceptingAnswers,
                ) => {
                    after.last_monotonic
                        >= before.countdown_until.ok_or(RoundError::InvalidEvent)?
                }
                (
                    RoundCause::Command {
                        command: RoundCommand::Close { .. },
                        ..
                    },
                    K::AnswersClosed,
                    S::AcceptingAnswers,
                    S::Scoring,
                ) => true,
                (
                    RoundCause::DeadlineElapsed,
                    K::AnswersClosed,
                    S::AcceptingAnswers,
                    S::Scoring,
                ) => after.last_monotonic > before.accept_until.ok_or(RoundError::InvalidEvent)?,
                (RoundCause::Scored, K::RoundScored, S::Scoring, S::Announcing) => true,
                (
                    RoundCause::Command {
                        command: RoundCommand::CancelVoice { .. },
                        ..
                    },
                    K::VoiceFinished,
                    S::Announcing,
                    S::ShowingResult,
                ) => {
                    after.voice_status
                        == Some(
                            if after.last_monotonic
                                > before.voice_deadline.ok_or(RoundError::InvalidEvent)?
                            {
                                VoiceCompletion::TimedOut
                            } else {
                                VoiceCompletion::Cancelled
                            },
                        )
                }
                (
                    RoundCause::Voice {
                        voice_job_id,
                        status,
                    },
                    K::VoiceFinished,
                    S::Announcing,
                    S::ShowingResult,
                ) => {
                    before.voice_job_id() == Some(voice_job_id)
                        && *status != VoiceCompletion::Queued
                        && after.voice_status == Some(*status)
                        && (*status != VoiceCompletion::TimedOut
                            || after.last_monotonic
                                >= before.voice_deadline.ok_or(RoundError::InvalidEvent)?)
                }
                (
                    RoundCause::Command {
                        command: RoundCommand::Skip { .. },
                        ..
                    },
                    K::RoundSkipped,
                    S::Preparing | S::Countdown | S::AcceptingAnswers | S::Scoring,
                    S::Idle,
                ) => true,
                (
                    RoundCause::SessionAborted { .. } | RoundCause::RecoveryContinued { .. },
                    K::RoundStopped,
                    S::Preparing | S::Countdown | S::AcceptingAnswers | S::Scoring,
                    S::Idle,
                ) => true,
                (
                    RoundCause::SessionAborted { .. } | RoundCause::RecoveryContinued { .. },
                    K::RoundStopped,
                    S::Announcing,
                    S::ShowingResult,
                ) => after.voice_status == Some(VoiceCompletion::Cancelled),
                _ => false,
            };
            if !valid {
                return Err(RoundError::InvalidEvent);
            }
            let cleared = after.state == S::Idle;
            if self.kind != K::RoundStarted
                && !cleared
                && (after.countdown_until != before.countdown_until
                    || after.accept_from != before.accept_from
                    || after.accept_until != before.accept_until)
            {
                return Err(RoundError::InvalidEvent);
            }
            if self.kind == K::RoundStarted
                && after.accept_from
                    != Some(
                        after
                            .last_monotonic
                            .checked_add(after.timing.countdown_ms)
                            .ok_or(RoundError::InvalidTiming)?,
                    )
            {
                return Err(RoundError::InvalidEvent);
            }
            if self.kind == K::AnswersClosed
                && after.closed_at
                    != Some(
                        after
                            .last_monotonic
                            .min(before.accept_until.ok_or(RoundError::InvalidEvent)?),
                    )
            {
                return Err(RoundError::InvalidEvent);
            }
            if self.kind == K::RoundScored
                && after.voice_deadline
                    != Some(
                        after
                            .last_monotonic
                            .checked_add(after.timing.voice_timeout_ms)
                            .ok_or(RoundError::InvalidTiming)?,
                    )
            {
                return Err(RoundError::InvalidEvent);
            }
            if before.result.is_some()
                && (after.result != before.result
                    || (!replaying && after.voice_deadline != before.voice_deadline)
                    || after.closed_at != before.closed_at)
            {
                return Err(RoundError::InvalidEvent);
            }
            if let RoundCause::Command { command, .. } = &self.cause {
                if command.session_id() != &after.session_id
                    || command.round_id() != Some(&after.round_id)
                {
                    return Err(RoundError::InvalidEvent);
                }
            }
        }
        if let Some(before) = previous {
            let mut expected = before.leaderboard.applied_round_ids.clone();
            if self.kind == K::RoundScored {
                expected.push(after.round_id.clone());
                expected.sort();
            }
            if expected != after.leaderboard.applied_round_ids {
                return Err(RoundError::InvalidEvent);
            }
            for entry in &before.leaderboard.participants {
                let current = after
                    .leaderboard
                    .participants
                    .iter()
                    .find(|p| p.participant.key() == entry.participant.key())
                    .ok_or(RoundError::InvalidEvent)?;
                if current.join_order != entry.join_order
                    || current.total_score < entry.total_score
                    || current.correct_answers_count < entry.correct_answers_count
                    || (self.kind != K::RoundScored
                        && (current.total_score != entry.total_score
                            || current.correct_answers_count != entry.correct_answers_count
                            || current.total_correct_response_time_ms
                                != entry.total_correct_response_time_ms))
                {
                    return Err(RoundError::InvalidEvent);
                }
            }
        } else if !after.leaderboard.applied_round_ids.is_empty() {
            return Err(RoundError::InvalidEvent);
        }
        Ok(())
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoundOutcome {
    pub event: RoundEvent,
    pub was_replayed: bool,
}
