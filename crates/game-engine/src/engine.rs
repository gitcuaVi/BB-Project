use crate::snapshot::MAX_SESSION_PARTICIPANTS;
use crate::{
    CommandId, EngineError, GamePackId, PackVersion, PinnedGamePack, SessionCommand, SessionError,
    SessionEvent, SessionOutcome, SessionSnapshot, SessionState, SessionTime, SessionView,
};
use live_quiz_domain::leaderboard::JoinOrder;
use live_quiz_domain::recovery::EventSequence;
use live_quiz_domain::{Leaderboard, Participant, SessionId};

pub trait SessionStore {
    type Error: std::error::Error;
    fn load_round_checkpoint(
        &mut self,
        _session_id: &SessionId,
    ) -> Result<Option<crate::rounds::RoundCheckpoint>, Self::Error> {
        Ok(None)
    }
    fn load_open_session(&mut self) -> Result<Option<SessionSnapshot>, Self::Error>;
    fn find_session_command(
        &mut self,
        command_id: &CommandId,
    ) -> Result<Option<SessionEvent>, Self::Error>;
    fn load_ready_game_pack(
        &mut self,
        id: &GamePackId,
        version: &PackVersion,
    ) -> Result<PinnedGamePack, Self::Error>;
    /// Atomically CAS the revision, persist metadata/audit and the terminal final snapshot.
    fn commit_session_event(&mut self, event: &SessionEvent)
    -> Result<SessionOutcome, Self::Error>;
}

#[derive(Debug)]
pub struct SessionEngine<S> {
    pub(crate) store: S,
    pub(crate) current: Option<SessionSnapshot>,
    pub(crate) leaderboard: Leaderboard,
    pub(crate) round: crate::rounds::RoundRuntime,
}
impl<S: SessionStore> SessionEngine<S> {
    /// Reads unfinished lifecycle only. Does not emit a transition or resume timer/audio.
    pub fn open(mut store: S) -> Result<Self, EngineError<S::Error>> {
        let current = store.load_open_session().map_err(EngineError::Store)?;
        let leaderboard = match &current {
            Some(snapshot) => {
                snapshot.validate()?;
                Leaderboard::restore(snapshot.leaderboard().clone()).map_err(SessionError::from)?
            }
            None => Leaderboard::new(),
        };
        let checkpoint = match &current {
            Some(snapshot) => store
                .load_round_checkpoint(snapshot.session_id())
                .map_err(EngineError::Store)?,
            None => None,
        };
        let recovery_required = checkpoint.as_ref().is_some_and(|r| !r.is_finished());
        if current
            .as_ref()
            .map(|s| s.round_sequence().get())
            .unwrap_or(0)
            != checkpoint.as_ref().map(|r| r.sequence().get()).unwrap_or(0)
        {
            return Err(crate::rounds::RoundError::InvalidCheckpoint.into());
        }
        Ok(Self {
            store,
            current,
            leaderboard,
            round: crate::rounds::RoundRuntime {
                checkpoint,
                answers: Vec::new(),
                recovery_required,
            },
        })
    }
    pub fn snapshot(&self) -> Option<SessionSnapshot> {
        self.current.as_ref().map(|snapshot| {
            let mut snapshot = snapshot.clone();
            snapshot.leaderboard = self.leaderboard.snapshot();
            if let Some(round) = &self.round.checkpoint {
                snapshot.round_sequence = round.sequence();
                snapshot.round_state = if snapshot.state().is_terminal() {
                    live_quiz_domain::RoundState::Idle
                } else {
                    round.state()
                };
            }
            snapshot
        })
    }
    pub fn session_view(&self) -> Option<SessionView<'_>> {
        let session = self.current.as_ref()?;
        Some(SessionView {
            session_id: session.session_id(),
            revision: session.revision(),
            round_sequence: self.round.checkpoint.as_ref().map_or(
                session.round_sequence(),
                crate::rounds::RoundCheckpoint::sequence,
            ),
            state: session.state(),
            game_pack: session.game_pack(),
            leaderboard: &self.leaderboard,
        })
    }
    pub fn into_store(self) -> S {
        self.store
    }

    pub fn execute(
        &mut self,
        command: SessionCommand,
        now: SessionTime,
    ) -> Result<SessionOutcome, EngineError<S::Error>> {
        if let Some(event) = self
            .store
            .find_session_command(command.command_id())
            .map_err(EngineError::Store)?
        {
            if event.command() != &command {
                return Err(SessionError::CommandConflict.into());
            }
            self.refresh_if_changed()?;
            return Ok(SessionOutcome {
                event,
                was_replayed: true,
            });
        }
        let snapshot = match &command {
            SessionCommand::Start {
                command_id,
                game_pack_id,
                game_pack_version,
            } => {
                if self
                    .current
                    .as_ref()
                    .is_some_and(|current| !current.state().is_terminal())
                {
                    return Err(SessionError::SessionInUse.into());
                }
                let pin = self
                    .store
                    .load_ready_game_pack(game_pack_id, game_pack_version)
                    .map_err(EngineError::Store)?;
                SessionSnapshot {
                    round_sequence: EventSequence::ZERO,
                    round_state: live_quiz_domain::RoundState::Idle,
                    session_id: SessionId::new(command_id.as_str()).map_err(SessionError::from)?,
                    revision: EventSequence::ZERO.next().map_err(SessionError::from)?,
                    session_state: SessionState::Active,
                    game_pack: pin,
                    started_at: now,
                    ended_at: None,
                    leaderboard: Leaderboard::new().snapshot(),
                }
            }
            SessionCommand::Transition {
                session_id,
                expected_state,
                transition,
                ..
            } => {
                let mut snapshot = self.snapshot().ok_or(SessionError::NoSession)?;
                if session_id != snapshot.session_id() {
                    return Err(SessionError::SessionMismatch.into());
                }
                if expected_state.is_some() && *expected_state != Some(snapshot.state()) {
                    return Err(SessionError::ExpectedStateMismatch.into());
                }
                if !matches!(transition, crate::SessionTransition::Abort { .. })
                    && self
                        .round
                        .checkpoint
                        .as_ref()
                        .is_some_and(|round| !round.is_finished())
                {
                    return Err(crate::rounds::RoundError::RoundInProgress.into());
                }
                snapshot.session_state = transition.target(snapshot.state())?;
                snapshot.revision = snapshot.revision.next().map_err(SessionError::from)?;
                snapshot.ended_at = snapshot.state().is_terminal().then_some(now);
                if snapshot.state().is_terminal() {
                    snapshot.round_state = live_quiz_domain::RoundState::Idle;
                }
                snapshot
            }
        };
        let previous = if matches!(&command, SessionCommand::Start { .. }) {
            None
        } else {
            self.current.as_ref()
        };
        let round_stop = if matches!(
            &command,
            SessionCommand::Transition {
                transition: crate::SessionTransition::Abort { .. },
                ..
            }
        ) {
            self.prepare_round_stop(command.command_id())?
        } else {
            None
        };
        let mut snapshot = snapshot;
        if let Some(stop) = &round_stop {
            snapshot.round_sequence = stop.checkpoint().sequence();
        }
        let event = SessionEvent {
            round_stop,
            schema_version: 1,
            event_kind: command.event_kind(),
            command,
            occurred_at: now,
            snapshot,
        };
        event.validate_after(previous)?;
        let outcome = self
            .store
            .commit_session_event(&event)
            .map_err(EngineError::Store)?;
        if outcome.was_replayed {
            self.refresh_if_changed()?;
            return Ok(outcome);
        }
        self.leaderboard =
            Leaderboard::restore(event.snapshot.leaderboard.clone()).map_err(SessionError::from)?;
        self.current = Some(event.snapshot.clone());
        if matches!(&event.command, SessionCommand::Start { .. }) {
            self.round = Default::default();
        }
        if let Some(stop) = &event.round_stop {
            self.round.checkpoint = Some(stop.checkpoint().clone());
            self.round.answers.clear();
            self.round.recovery_required = false;
        }
        Ok(outcome)
    }

    /// Idempotent by participant identity. No score changes; durability at lifecycle checkpoints.
    pub fn record_participant(
        &mut self,
        participant: &Participant,
    ) -> Result<JoinOrder, SessionError> {
        let current = self.current.as_ref().ok_or(SessionError::NoSession)?;
        if current.state() != SessionState::Active {
            return Err(SessionError::InvalidTransition {
                state: current.state(),
            });
        }
        let snapshot = self.leaderboard.snapshot();
        if snapshot.participants.len() >= MAX_SESSION_PARTICIPANTS
            && self.leaderboard.standing_of(&participant.key()).is_none()
        {
            return Err(SessionError::ParticipantLimit);
        }
        Ok(self.leaderboard.record_participation(participant))
    }

    pub(crate) fn refresh_if_changed(&mut self) -> Result<(), EngineError<S::Error>> {
        let latest = self.store.load_open_session().map_err(EngineError::Store)?;
        match (&self.current, &latest) {
            (Some(current), Some(latest))
                if current.session_id() == latest.session_id()
                    && current.revision() == latest.revision()
                    && current.round_sequence() == latest.round_sequence() =>
            {
                return Ok(());
            }
            (Some(current), None) if current.state().is_terminal() => return Ok(()),
            _ => {}
        }
        let board = match &latest {
            Some(snapshot) => {
                snapshot.validate()?;
                Leaderboard::restore(snapshot.leaderboard().clone()).map_err(SessionError::from)?
            }
            None => Leaderboard::new(),
        };
        let checkpoint = match &latest {
            Some(s) => self
                .store
                .load_round_checkpoint(s.session_id())
                .map_err(EngineError::Store)?,
            None => None,
        };
        if latest
            .as_ref()
            .map(|s| s.round_sequence().get())
            .unwrap_or(0)
            != checkpoint.as_ref().map(|r| r.sequence().get()).unwrap_or(0)
        {
            return Err(crate::rounds::RoundError::InvalidCheckpoint.into());
        }
        self.current = latest;
        self.leaderboard = board;
        self.round.checkpoint = checkpoint;
        self.round.answers.clear();
        self.round.recovery_required = self
            .round
            .checkpoint
            .as_ref()
            .is_some_and(|r| !r.is_finished());
        Ok(())
    }
}
