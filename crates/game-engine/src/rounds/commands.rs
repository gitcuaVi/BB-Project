use super::runtime::{check_clock, clear_unscored};
use super::*;
use crate::{EngineError, SessionEngine, SessionState};
use live_quiz_domain::{RoundId, RoundState};

impl<S: RoundStore> SessionEngine<S> {
    pub fn execute_round(
        &mut self,
        command: RoundCommand,
        clock: RoundClock,
        timing: RoundTiming,
    ) -> Result<RoundOutcome, EngineError<S::Error>> {
        self.execute_round_checked(command, None, clock, timing)
    }
    pub fn execute_round_checked(
        &mut self,
        command: RoundCommand,
        expected_state: Option<RoundState>,
        clock: RoundClock,
        timing: RoundTiming,
    ) -> Result<RoundOutcome, EngineError<S::Error>> {
        if let Some(event) = self
            .store
            .find_round_command(command.command_id())
            .map_err(EngineError::Store)?
        {
            if event.cause()
                != &(RoundCause::Command {
                    command: command.clone(),
                    expected_state,
                })
            {
                return Err(RoundError::CommandConflict.into());
            }
            self.refresh_if_changed()?;
            return Ok(RoundOutcome {
                event,
                was_replayed: true,
            });
        }
        let session = self.snapshot().ok_or(RoundError::NotActive)?;
        if session.state() != SessionState::Active {
            return Err(RoundError::NotActive.into());
        }
        if command.session_id() != session.session_id() {
            return Err(RoundError::WrongSession.into());
        }
        let before = self.round.checkpoint.as_ref();
        if expected_state.is_some_and(|expected| {
            expected != before.map(|r| r.state()).unwrap_or(RoundState::Idle)
        }) {
            return Err(RoundError::ExpectedStateMismatch.into());
        }
        let (checkpoint, kind) = match &command {
            RoundCommand::Prepare {
                command_id,
                question_id,
                ..
            } => {
                if self.round.recovery_required {
                    return Err(RoundError::RecoveryRequired.into());
                }
                if before.is_some_and(|r| !r.is_finished()) {
                    return Err(RoundError::RoundInProgress.into());
                }
                if before.is_some_and(|r| r.epoch() == &clock.epoch && clock.now < r.last_monotonic)
                {
                    return Err(RoundError::ClockWentBack.into());
                }
                let round_number = before.map(|r| r.round_number + 1).unwrap_or(1);
                if round_number > 500 {
                    return Err(RoundError::QuestionsExhausted.into());
                }
                let question = match self
                    .store
                    .load_round_question(&session, question_id.as_ref())
                {
                    Ok(question) => question,
                    Err(source) => {
                        // A concurrent identical Prepare may have consumed the last eligible question
                        // after the first receipt lookup. Prefer its durable receipt over a new error.
                        if let Some(event) = self
                            .store
                            .find_round_command(command.command_id())
                            .map_err(EngineError::Store)?
                        {
                            if event.cause()
                                != &(RoundCause::Command {
                                    command: command.clone(),
                                    expected_state,
                                })
                            {
                                return Err(RoundError::CommandConflict.into());
                            }
                            self.refresh_if_changed()?;
                            return Ok(RoundOutcome {
                                event,
                                was_replayed: true,
                            });
                        }
                        return Err(EngineError::Store(source));
                    }
                };
                (
                    RoundCheckpoint {
                        session_id: session.session_id().clone(),
                        package_id: session.game_pack().package_id().clone(),
                        session_revision: session.revision(),
                        sequence: session.round_sequence().next().map_err(RoundError::from)?,
                        round_id: RoundId::new(command_id.as_str()).map_err(RoundError::from)?,
                        round_number,
                        question,
                        epoch: clock.epoch.clone(),
                        state: RoundState::Preparing,
                        last_monotonic: clock.now,
                        countdown_until: None,
                        accept_from: None,
                        accept_until: None,
                        closed_at: None,
                        voice_deadline: None,
                        voice_status: None,
                        replay_voice_job_id: None,
                        result: None,
                        leaderboard: self.leaderboard.snapshot(),
                        skipped: false,
                        timing,
                    },
                    RoundEventKind::RoundPrepared,
                )
            }
            _ => {
                let before = before.ok_or(RoundError::NoRound)?;
                if command.round_id() != Some(before.round_id()) {
                    return Err(RoundError::WrongRound.into());
                }
                let skipping = matches!(command, RoundCommand::Skip { .. });
                let replaying = matches!(command, RoundCommand::ReplayVoice { .. });
                if self.round.recovery_required && !skipping {
                    return Err(RoundError::RecoveryRequired.into());
                }
                if !skipping && (!replaying || before.epoch == clock.epoch) {
                    check_clock(before, &clock)?;
                }
                let mut checkpoint = before.clone();
                checkpoint.sequence = checkpoint.sequence.next().map_err(RoundError::from)?;
                checkpoint.session_revision = session.revision();
                checkpoint.last_monotonic = if checkpoint.epoch == clock.epoch {
                    checkpoint.last_monotonic.max(clock.now)
                } else {
                    checkpoint.last_monotonic
                };
                checkpoint.leaderboard = self.leaderboard.snapshot();
                let kind = match command {
                    RoundCommand::ReplayVoice { ref command_id, .. } => {
                        if before.state != RoundState::ShowingResult {
                            return Err(RoundError::InvalidState.into());
                        }
                        checkpoint.state = RoundState::Announcing;
                        checkpoint.epoch = clock.epoch.clone();
                        checkpoint.last_monotonic = clock.now;
                        checkpoint.replay_voice_job_id =
                            Some(RoundId::new(command_id.as_str()).map_err(RoundError::from)?);
                        checkpoint.voice_status = Some(VoiceCompletion::Queued);
                        checkpoint.voice_deadline = Some(
                            clock
                                .now
                                .checked_add(checkpoint.timing.voice_timeout_ms)
                                .ok_or(RoundError::InvalidTiming)?,
                        );
                        RoundEventKind::VoiceReplayed
                    }
                    RoundCommand::Start { .. } => {
                        if before.state != RoundState::Preparing {
                            return Err(RoundError::InvalidState.into());
                        }
                        let from = clock
                            .now
                            .checked_add(checkpoint.timing.countdown_ms)
                            .ok_or(RoundError::InvalidTiming)?;
                        let until = from
                            .checked_add(checkpoint.question.duration().as_duration())
                            .ok_or(RoundError::InvalidTiming)?;
                        checkpoint.state = RoundState::Countdown;
                        checkpoint.countdown_until = Some(from);
                        checkpoint.accept_from = Some(from);
                        checkpoint.accept_until = Some(until);
                        RoundEventKind::RoundStarted
                    }
                    RoundCommand::Close { .. } => {
                        if before.state != RoundState::AcceptingAnswers {
                            return Err(RoundError::InvalidState.into());
                        }
                        checkpoint.state = RoundState::Scoring;
                        checkpoint.closed_at = Some(
                            clock.now.min(
                                checkpoint
                                    .accept_until
                                    .ok_or(RoundError::InvalidCheckpoint)?,
                            ),
                        );
                        RoundEventKind::AnswersClosed
                    }
                    RoundCommand::CancelVoice { .. } => {
                        if before.state != RoundState::Announcing {
                            return Err(RoundError::InvalidState.into());
                        }
                        checkpoint.state = RoundState::ShowingResult;
                        checkpoint.voice_status = Some(
                            if clock.now
                                > before.voice_deadline.ok_or(RoundError::InvalidCheckpoint)?
                            {
                                VoiceCompletion::TimedOut
                            } else {
                                VoiceCompletion::Cancelled
                            },
                        );
                        RoundEventKind::VoiceFinished
                    }
                    RoundCommand::Skip { .. } => {
                        if before.is_finished() || before.result.is_some() {
                            return Err(RoundError::InvalidState.into());
                        }
                        clear_unscored(&mut checkpoint);
                        RoundEventKind::RoundSkipped
                    }
                    RoundCommand::Prepare { .. } => return Err(RoundError::InvalidState.into()),
                };
                (checkpoint, kind)
            }
        };
        let event = RoundEvent {
            schema_version: 1,
            kind,
            cause: RoundCause::Command {
                command,
                expected_state,
            },
            checkpoint,
        };
        self.persist_round(event, None)
    }
}
