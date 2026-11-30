use super::*;
use crate::{EngineError, SessionEngine, SessionState, SessionStore};
use live_quiz_domain::scoring::{RoundScoringContext, ScoringRules, WindowPosition, score_round};
use live_quiz_domain::{AnswerEvent, Leaderboard, RoundId, RoundState};

impl<S: SessionStore> SessionEngine<S> {
    pub fn needs_round_recovery(&self) -> bool {
        self.round.recovery_required
    }
    /// Round identity and phase for operator controls, including during recovery.
    pub fn round_control_state(&self) -> (RoundState, Option<&RoundId>) {
        self.round
            .checkpoint
            .as_ref()
            .map_or((RoundState::Idle, None), |round| {
                let state = round.state();
                (state, (state != RoundState::Idle).then(|| round.round_id()))
            })
    }
    pub fn round_view(&self) -> Result<Option<RoundView>, RoundError> {
        if self.round.recovery_required {
            return Err(RoundError::RecoveryRequired);
        }
        self.round
            .checkpoint
            .as_ref()
            .map(|r| r.view(self.round.answers.len()))
            .transpose()
            .map(Option::flatten)
    }
    pub(crate) fn prepare_round_stop(
        &self,
        command_id: &CommandId,
    ) -> Result<Option<RoundEvent>, RoundError> {
        let Some(before) = &self.round.checkpoint else {
            return Ok(None);
        };
        if before.is_finished() {
            return Ok(None);
        }
        let mut checkpoint = before.clone();
        checkpoint.sequence = checkpoint.sequence.next()?;
        checkpoint.session_revision = self
            .current
            .as_ref()
            .ok_or(RoundError::NotActive)?
            .revision();
        checkpoint.leaderboard = self.leaderboard.snapshot();
        if checkpoint.result.is_some() {
            checkpoint.state = RoundState::ShowingResult;
            checkpoint.voice_status = Some(VoiceCompletion::Cancelled);
        } else {
            clear_unscored(&mut checkpoint);
        }
        let event = RoundEvent {
            schema_version: 1,
            kind: RoundEventKind::RoundStopped,
            cause: RoundCause::SessionAborted {
                command_id: command_id.clone(),
            },
            checkpoint,
        };
        event.validate_after(Some(before))?;
        Ok(Some(event))
    }
    /// Typed answer boundary only. Platform/network ingestion durability belongs to 03.03.
    pub fn admit_answer(
        &mut self,
        answer: AnswerEvent,
        epoch: &ClockEpochId,
    ) -> Result<AnswerAdmission, RoundError> {
        let session = self.current.as_ref().ok_or(RoundError::NotActive)?;
        if session.state() != SessionState::Active {
            return Err(RoundError::NotActive);
        }
        if self.round.recovery_required {
            return Err(RoundError::RecoveryRequired);
        }
        let round = self.round.checkpoint.as_mut().ok_or(RoundError::NoRound)?;
        if round.state != RoundState::AcceptingAnswers {
            return Err(RoundError::InvalidState);
        }
        if answer.round_id() != &round.round_id {
            return Err(RoundError::WrongRound);
        }
        if &round.epoch != epoch {
            return Err(RoundError::ClockEpochMismatch);
        }
        if round.window()?.position_of(answer.received_at()) != WindowPosition::Inside {
            return Err(RoundError::OutsideWindow);
        }
        if let Some(existing) = self.round.answers.iter().find(|a| {
            a.event_id() == answer.event_id()
                && a.participant().key().platform == answer.participant().key().platform
        }) {
            return if existing == &answer {
                Ok(AnswerAdmission::AlreadyBuffered)
            } else {
                Err(RoundError::EventConflict)
            };
        }
        if self.round.answers.len() >= 10000 {
            return Err(RoundError::BufferFull);
        }
        // Preserve deterministic participation order from the local worker, never UI timestamps.
        if self
            .leaderboard
            .standing_of(&answer.participant().key())
            .is_none()
            && self.leaderboard.participants_count() >= crate::snapshot::MAX_SESSION_PARTICIPANTS
        {
            return Err(RoundError::BufferFull);
        }
        self.leaderboard.record_participation(answer.participant());
        round.last_monotonic = round.last_monotonic.max(answer.received_at());
        self.round.answers.push(answer);
        Ok(AnswerAdmission::Buffered)
    }
}

impl<S: RoundStore> SessionEngine<S> {
    /// Advances at most one transition. The worker may poll again until None, with bounded work.
    pub fn poll_round(
        &mut self,
        clock: RoundClock,
    ) -> Result<Option<RoundOutcome>, EngineError<S::Error>> {
        if self
            .current
            .as_ref()
            .is_none_or(|s| s.state() != SessionState::Active)
        {
            return Ok(None);
        }
        if self.round.recovery_required {
            return Err(RoundError::RecoveryRequired.into());
        }
        let Some(before) = self.round.checkpoint.as_ref() else {
            return Ok(None);
        };
        if before.is_finished() || before.state == RoundState::Preparing {
            return Ok(None);
        }
        check_clock(before, &clock)?;
        let sequence = before.sequence.next().map_err(RoundError::from)?;
        let next_checkpoint = || {
            let mut checkpoint = before.clone();
            checkpoint.sequence = sequence;
            checkpoint.last_monotonic = clock.now;
            checkpoint
        };
        let mut settlement = None;
        let (mut checkpoint, kind, cause) = match before.state {
            RoundState::Countdown
                if clock.now
                    >= before
                        .countdown_until
                        .ok_or(RoundError::InvalidCheckpoint)? =>
            {
                let mut checkpoint = next_checkpoint();
                checkpoint.state = RoundState::AcceptingAnswers;
                (
                    checkpoint,
                    RoundEventKind::AnswersOpened,
                    RoundCause::CountdownElapsed,
                )
            }
            RoundState::AcceptingAnswers
                if clock.now > before.accept_until.ok_or(RoundError::InvalidCheckpoint)? =>
            {
                let mut checkpoint = next_checkpoint();
                checkpoint.state = RoundState::Scoring;
                checkpoint.closed_at = checkpoint.accept_until;
                (
                    checkpoint,
                    RoundEventKind::AnswersClosed,
                    RoundCause::DeadlineElapsed,
                )
            }
            RoundState::Scoring => {
                let mut checkpoint = next_checkpoint();
                let scoring = score_round(
                    RoundScoringContext {
                        round_id: &before.round_id,
                        question: &before.question,
                        window: before.window()?,
                        rules: ScoringRules::default(),
                    },
                    &self.round.answers,
                )
                .map_err(RoundError::from)?;
                let mut board = self.leaderboard.clone();
                board
                    .apply_round(&before.round_id, &scoring.awards)
                    .map_err(RoundError::from)?;
                checkpoint.state = RoundState::Announcing;
                checkpoint.result = Some(scoring.result.clone());
                checkpoint.leaderboard = board.snapshot();
                checkpoint.voice_status = Some(VoiceCompletion::Queued);
                checkpoint.voice_deadline = Some(
                    clock
                        .now
                        .checked_add(before.timing.voice_timeout_ms)
                        .ok_or(RoundError::InvalidTiming)?,
                );
                settlement = Some(
                    RoundSettlement::new(
                        before.session_id.clone(),
                        before.round_id.clone(),
                        scoring.result,
                        &board,
                    )
                    .map_err(RoundError::from)?,
                );
                (checkpoint, RoundEventKind::RoundScored, RoundCause::Scored)
            }
            RoundState::Announcing
                if clock.now >= before.voice_deadline.ok_or(RoundError::InvalidCheckpoint)? =>
            {
                let mut checkpoint = next_checkpoint();
                checkpoint.state = RoundState::ShowingResult;
                checkpoint.voice_status = Some(VoiceCompletion::TimedOut);
                (
                    checkpoint,
                    RoundEventKind::VoiceFinished,
                    RoundCause::Voice {
                        voice_job_id: before
                            .voice_job_id()
                            .ok_or(RoundError::InvalidCheckpoint)?
                            .clone(),
                        status: VoiceCompletion::TimedOut,
                    },
                )
            }
            _ => return Ok(None),
        };
        if settlement.is_none() {
            checkpoint.leaderboard = self.leaderboard.snapshot();
        }
        let event = RoundEvent {
            schema_version: 1,
            kind,
            cause,
            checkpoint,
        };
        Ok(Some(self.persist_round(event, settlement.as_ref())?))
    }

    pub fn finish_round_voice(
        &mut self,
        job: &RoundId,
        status: VoiceCompletion,
        clock: RoundClock,
    ) -> Result<Option<RoundOutcome>, EngineError<S::Error>> {
        let Some(before) = self.round.checkpoint.as_ref() else {
            return Ok(None);
        };
        if before.voice_job_id() != Some(job)
            || before.state != RoundState::Announcing
            || self
                .current
                .as_ref()
                .is_none_or(|s| s.state() != SessionState::Active)
        {
            return Ok(None);
        }
        if self.round.recovery_required {
            return Err(RoundError::RecoveryRequired.into());
        }
        if matches!(status, VoiceCompletion::Queued | VoiceCompletion::TimedOut) {
            return Err(RoundError::InvalidState.into());
        }
        check_clock(before, &clock)?;
        let status = if clock.now > before.voice_deadline.ok_or(RoundError::InvalidCheckpoint)? {
            VoiceCompletion::TimedOut
        } else {
            status
        };
        let mut checkpoint = before.clone();
        checkpoint.sequence = checkpoint.sequence.next().map_err(RoundError::from)?;
        checkpoint.last_monotonic = clock.now;
        checkpoint.state = RoundState::ShowingResult;
        checkpoint.voice_status = Some(status);
        checkpoint.leaderboard = self.leaderboard.snapshot();
        let event = RoundEvent {
            schema_version: 1,
            kind: RoundEventKind::VoiceFinished,
            cause: RoundCause::Voice {
                voice_job_id: job.clone(),
                status,
            },
            checkpoint,
        };
        Ok(Some(self.persist_round(event, None)?))
    }

    pub(crate) fn persist_round(
        &mut self,
        event: RoundEvent,
        settlement: Option<&RoundSettlement>,
    ) -> Result<RoundOutcome, EngineError<S::Error>> {
        event.validate_after(self.round.checkpoint.as_ref())?;
        let outcome = self
            .store
            .commit_round_event(&event, settlement)
            .map_err(EngineError::Store)?;
        if outcome.was_replayed {
            self.refresh_if_changed()?;
            return Ok(outcome);
        }
        let round = outcome.event.checkpoint();
        self.leaderboard =
            Leaderboard::restore(round.leaderboard.clone()).map_err(RoundError::from)?;
        if let Some(session) = &mut self.current {
            session.round_sequence = round.sequence;
            session.round_state = round.state;
            session.leaderboard = round.leaderboard.clone();
        }
        if matches!(
            outcome.event.kind(),
            RoundEventKind::RoundPrepared
                | RoundEventKind::RoundScored
                | RoundEventKind::RoundSkipped
        ) {
            self.round.answers.clear();
        }
        self.round.checkpoint = Some(round.clone());
        self.round.recovery_required = false;
        Ok(outcome)
    }
}
pub(super) fn check_clock(round: &RoundCheckpoint, clock: &RoundClock) -> Result<(), RoundError> {
    if round.epoch != clock.epoch {
        return Err(RoundError::ClockEpochMismatch);
    }
    if clock.now < round.last_monotonic {
        return Err(RoundError::ClockWentBack);
    }
    Ok(())
}
pub(super) fn clear_unscored(round: &mut RoundCheckpoint) {
    round.state = RoundState::Idle;
    round.skipped = true;
    round.countdown_until = None;
    round.accept_from = None;
    round.accept_until = None;
    round.closed_at = None;
    round.voice_deadline = None;
    round.voice_status = None;
    round.replay_voice_job_id = None;
    round.result = None;
}
