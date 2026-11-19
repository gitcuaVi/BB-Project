//! Internal runtime snapshots; never send these (which contain Question answers) to a UI.
use crate::rounds::{
    RoundCause, RoundCheckpoint, RoundClock, RoundError, RoundOutcome, RoundStore,
};
use crate::{
    AbortReason, CommandId, EngineError, SessionCommand, SessionEngine, SessionError,
    SessionOutcome, SessionSnapshot, SessionState, SessionTime, SessionTransition,
};
use live_quiz_domain::{DurationMs, Leaderboard, MonotonicMs, ids::ClockEpochId};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuntimeSnapshot {
    pub schema_version: u32,
    pub session: SessionSnapshot,
    pub round: Option<RoundCheckpoint>,
}
impl RuntimeSnapshot {
    pub fn validate(&self) -> Result<(), RoundError> {
        self.session
            .validate()
            .map_err(|_| RoundError::InvalidCheckpoint)?;
        if self.schema_version != 1 {
            return Err(RoundError::InvalidCheckpoint);
        }
        if let Some(round) = &self.round {
            round.validate()?;
            validate_registry_extension(round.leaderboard(), self.session.leaderboard())?;
            if round.session_id() != self.session.session_id()
                || round.package_id() != self.session.game_pack().package_id()
                || round.sequence() != self.session.round_sequence()
                || round.session_revision() > self.session.revision()
                || (!self.session.state().is_terminal()
                    && self.session.round_state() != round.state())
                || ((self.session.state().is_terminal()
                    || self.session.state() == SessionState::Paused)
                    && !round.is_finished())
            {
                return Err(RoundError::InvalidCheckpoint);
            }
        } else if self.session.round_sequence().get() != 0 {
            return Err(RoundError::InvalidCheckpoint);
        }
        Ok(())
    }
    /// Periodic checkpoints may add zero-score participants/name updates between transitions.
    /// They cannot alter a journal decision, result, prior score, or join order.
    pub fn validate_against(&self, journal: &Self) -> Result<(), RoundError> {
        self.validate()?;
        let mut expected = journal.session.clone();
        expected.leaderboard = self.session.leaderboard().clone();
        if expected != self.session {
            return Err(RoundError::InvalidCheckpoint);
        }
        match (&self.round, &journal.round) {
            (Some(current), Some(previous)) => current.validate_checkpoint_extension(previous)?,
            (None, None) => {}
            _ => return Err(RoundError::InvalidCheckpoint),
        }
        validate_registry_extension(journal.session.leaderboard(), self.session.leaderboard())?;
        Ok(())
    }
}
fn validate_registry_extension(
    previous: &live_quiz_domain::leaderboard::LeaderboardSnapshot,
    current: &live_quiz_domain::leaderboard::LeaderboardSnapshot,
) -> Result<(), RoundError> {
    if previous.applied_round_ids != current.applied_round_ids
        || previous.previous_ranks != current.previous_ranks
    {
        return Err(RoundError::InvalidCheckpoint);
    }
    for participant in &previous.participants {
        let found = current
            .participants
            .iter()
            .find(|p| p.participant.key() == participant.participant.key())
            .ok_or(RoundError::InvalidCheckpoint)?;
        if found.join_order != participant.join_order
            || found.total_score != participant.total_score
            || found.correct_answers_count != participant.correct_answers_count
            || found.total_correct_response_time_ms != participant.total_correct_response_time_ms
        {
            return Err(RoundError::InvalidCheckpoint);
        }
    }
    for participant in &current.participants {
        if !previous
            .participants
            .iter()
            .any(|p| p.participant.key() == participant.participant.key())
            && (participant.total_score.get() != 0
                || participant.correct_answers_count.get() != 0
                || participant.total_correct_response_time_ms.get() != 0)
        {
            return Err(RoundError::InvalidCheckpoint);
        }
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuntimeSnapshotRejection {
    Checksum,
    Version,
    Payload,
    Metadata,
    JournalMismatch,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RejectedRuntimeSnapshot {
    pub number: u64,
    pub reason: RuntimeSnapshotRejection,
}
#[derive(Debug, Clone)]
pub struct RuntimeRecoveryReport {
    pub state: RuntimeSnapshot,
    pub selected_snapshot: Option<u64>,
    pub rejected_snapshots: Vec<RejectedRuntimeSnapshot>,
    pub replayed_transitions: usize,
}
pub trait RuntimeRecoveryStore: RoundStore {
    fn recover_open_runtime(&mut self) -> Result<Option<RuntimeRecoveryReport>, Self::Error>;
    fn checkpoint_runtime(&mut self, snapshot: &RuntimeSnapshot) -> Result<(), Self::Error>;
}
impl<S: RuntimeRecoveryStore> SessionEngine<S> {
    pub fn restore(
        mut store: S,
    ) -> Result<(Self, Option<RuntimeRecoveryReport>), EngineError<S::Error>> {
        let report = store.recover_open_runtime().map_err(EngineError::Store)?;
        let Some(recovered) = report.as_ref() else {
            return Ok((Self::open(store)?, None));
        };
        recovered.state.validate()?;
        let current = recovered.state.session.clone();
        let leaderboard =
            Leaderboard::restore(current.leaderboard().clone()).map_err(SessionError::from)?;
        let checkpoint = recovered.state.round.clone();
        let recovery_required = checkpoint.as_ref().is_some_and(|r| !r.is_finished());
        Ok((
            Self {
                store,
                current: Some(current),
                leaderboard,
                round: crate::rounds::RoundRuntime {
                    checkpoint,
                    answers: Vec::new(),
                    recovery_required,
                },
            },
            report,
        ))
    }
    pub fn checkpoint_runtime(&mut self) -> Result<(), EngineError<S::Error>> {
        let snapshot = RuntimeSnapshot {
            schema_version: 1,
            session: self.snapshot().ok_or(SessionError::NoSession)?,
            round: self.round.checkpoint.clone(),
        };
        snapshot.validate()?;
        self.store
            .checkpoint_runtime(&snapshot)
            .map_err(EngineError::Store)
    }
}
impl<S: RoundStore> SessionEngine<S> {
    /// Explicit operator choice. Ends an interrupted round without recreating its lost buffer
    /// or replaying audio; committed scores survive. No transition occurs just by loading.
    pub fn continue_recovered(
        &mut self,
        command_id: CommandId,
    ) -> Result<Option<RoundOutcome>, EngineError<S::Error>> {
        if self
            .store
            .find_session_command(&command_id)
            .map_err(EngineError::Store)?
            .is_some()
        {
            return Err(RoundError::CommandConflict.into());
        }
        if let Some(event) = self
            .store
            .find_round_command(&command_id)
            .map_err(EngineError::Store)?
        {
            if event.cause() != &(RoundCause::RecoveryContinued { command_id }) {
                return Err(RoundError::CommandConflict.into());
            }
            self.refresh_if_changed()?;
            return Ok(Some(RoundOutcome {
                event,
                was_replayed: true,
            }));
        }
        if !self.needs_round_recovery() {
            return Ok(None);
        }
        let mut event = self
            .prepare_round_stop(&command_id)?
            .ok_or(RoundError::NoRound)?;
        event.cause = RoundCause::RecoveryContinued { command_id };
        self.persist_round(event, None).map(Some)
    }
    pub fn terminate_recovered(
        &mut self,
        command_id: CommandId,
        now: SessionTime,
    ) -> Result<SessionOutcome, EngineError<S::Error>> {
        let session_id = self
            .current
            .as_ref()
            .ok_or(SessionError::NoSession)?
            .session_id()
            .clone();
        self.execute(
            SessionCommand::Transition {
                command_id,
                session_id,
                expected_state: None,
                transition: SessionTransition::Abort {
                    reason_code: AbortReason::RecoveryTerminated,
                },
            },
            now,
        )
    }
}
#[derive(Debug)]
pub struct CheckpointSchedule {
    interval: DurationMs,
    last: Option<(ClockEpochId, MonotonicMs)>,
}
impl CheckpointSchedule {
    pub fn new(interval: DurationMs) -> Result<Self, RoundError> {
        if interval.get() == 0 || interval.get() > 60000 {
            return Err(RoundError::InvalidTiming);
        }
        Ok(Self {
            interval,
            last: None,
        })
    }
    pub fn poll<S: RuntimeRecoveryStore>(
        &mut self,
        engine: &mut SessionEngine<S>,
        clock: RoundClock,
    ) -> Result<bool, EngineError<S::Error>> {
        if let Some((epoch, last)) = &self.last {
            if epoch != &clock.epoch {
                return Err(RoundError::ClockEpochMismatch.into());
            }
            if clock.now < *last {
                return Err(RoundError::ClockWentBack.into());
            }
            if clock.now.get() - last.get() < self.interval.get() {
                return Ok(false);
            }
        }
        engine.checkpoint_runtime()?;
        self.last = Some((clock.epoch, clock.now));
        Ok(true)
    }
}
