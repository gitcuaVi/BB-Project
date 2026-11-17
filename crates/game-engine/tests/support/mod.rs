#![allow(dead_code)]
use live_quiz_domain::{DisplayName, Participant, ParticipantKey, Platform, SessionId, UserId};
use live_quiz_game_engine::*;
use std::{cell::Cell, io, rc::Rc};
pub type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;
pub fn time() -> TestResult<SessionTime> {
    Ok(SessionTime::from_unix_millis(1_794_787_200_000)?)
}
pub fn pin() -> TestResult<PinnedGamePack> {
    Ok(PinnedGamePack::try_from(PinnedGamePackRecord {
        package_id: PackageId::new("package-1")?,
        game_pack_id: GamePackId::new("pack-1")?,
        game_pack_version: PackVersion::new("1.0.0")?,
        title: "Quiz".to_owned(),
        total_questions_count: 3,
    })?)
}
pub fn start(id: &str) -> TestResult<SessionCommand> {
    Ok(SessionCommand::Start {
        command_id: CommandId::new(id)?,
        game_pack_id: GamePackId::new("pack-1")?,
        game_pack_version: PackVersion::new("1.0.0")?,
    })
}
pub fn change(
    id: &str,
    session: &str,
    transition: SessionTransition,
) -> TestResult<SessionCommand> {
    Ok(SessionCommand::Transition {
        command_id: CommandId::new(id)?,
        session_id: SessionId::new(session)?,
        expected_state: None,
        transition,
    })
}
pub fn participant(platform: Platform, name: &str) -> TestResult<Participant> {
    Ok(Participant::new(
        ParticipantKey {
            platform,
            user_id: UserId::new("viewer-1")?,
        },
        DisplayName::new(name)?,
        None,
    ))
}
#[derive(Debug)]
pub struct MemoryStore {
    pub event_claims: Vec<(Platform, live_quiz_domain::EventId)>,
    pub rounds: Vec<live_quiz_game_engine::rounds::RoundEvent>,
    pub questions: Vec<live_quiz_domain::Question>,
    pub pin: PinnedGamePack,
    pub events: Vec<SessionEvent>,
    pub fail: Rc<Cell<bool>>,
}
impl MemoryStore {
    pub fn new() -> TestResult<Self> {
        Ok(Self {
            event_claims: Vec::new(),
            rounds: Vec::new(),
            questions: {
                let fixture: serde_json::Value = serde_json::from_str(include_str!(
                    "../../../../contracts/fixtures/game-pack-content/valid/mixed-question-types.json"
                ))?;
                serde_json::from_value(fixture["message"]["questions"].clone())?
            },
            pin: pin()?,
            events: Vec::new(),
            fail: Rc::new(Cell::new(false)),
        })
    }
}
impl live_quiz_game_engine::idempotency::EventDedupStore for MemoryStore {
    fn claim_platform_event(
        &mut self,
        claim: &live_quiz_game_engine::idempotency::PlatformEventClaim,
    ) -> Result<live_quiz_game_engine::idempotency::EventClaimOutcome, Self::Error> {
        use live_quiz_game_engine::idempotency::EventClaimOutcome;
        if self.fail.get() {
            return Err(io::Error::other("injected claim failure"));
        }
        let key = (claim.platform, claim.event_id.clone());
        if self.event_claims.contains(&key) {
            return Ok(EventClaimOutcome::Duplicate);
        }
        self.event_claims.push(key);
        Ok(EventClaimOutcome::Claimed)
    }
}
impl SessionStore for MemoryStore {
    type Error = io::Error;
    fn load_round_checkpoint(
        &mut self,
        id: &SessionId,
    ) -> Result<Option<live_quiz_game_engine::rounds::RoundCheckpoint>, Self::Error> {
        Ok(self
            .rounds
            .iter()
            .rev()
            .find(|e| e.checkpoint().session_id() == id)
            .map(|e| e.checkpoint().clone()))
    }
    fn load_open_session(&mut self) -> Result<Option<SessionSnapshot>, Self::Error> {
        let snapshot = self
            .events
            .last()
            .filter(|event| !event.snapshot().state().is_terminal())
            .map(|event| event.snapshot().clone());
        snapshot
            .map(|s| {
                match self
                    .rounds
                    .iter()
                    .rev()
                    .find(|r| r.checkpoint().session_id() == s.session_id())
                {
                    Some(round) => s
                        .with_round_checkpoint(round.checkpoint())
                        .map_err(io::Error::other),
                    None => Ok(s),
                }
            })
            .transpose()
    }
    fn find_session_command(
        &mut self,
        id: &CommandId,
    ) -> Result<Option<SessionEvent>, Self::Error> {
        Ok(self
            .events
            .iter()
            .find(|event| event.command().command_id() == id)
            .cloned())
    }
    fn load_ready_game_pack(
        &mut self,
        _: &GamePackId,
        _: &PackVersion,
    ) -> Result<PinnedGamePack, Self::Error> {
        Ok(self.pin.clone())
    }
    fn commit_session_event(
        &mut self,
        event: &SessionEvent,
    ) -> Result<SessionOutcome, Self::Error> {
        if self.fail.get() {
            return Err(io::Error::other("injected store failure"));
        }
        let previous = if matches!(event.command(), SessionCommand::Start { .. }) {
            None
        } else {
            self.events.last().map(SessionEvent::snapshot)
        };
        event.validate_after(previous).map_err(io::Error::other)?;
        if let Some(stop) = event.round_stop() {
            stop.validate_after(self.rounds.last().map(|r| r.checkpoint()))
                .map_err(io::Error::other)?;
            self.rounds.push(stop.clone());
        }
        self.events.push(event.clone());
        Ok(SessionOutcome {
            event: event.clone(),
            was_replayed: false,
        })
    }
}
impl live_quiz_game_engine::rounds::RoundStore for MemoryStore {
    fn find_round_command(
        &mut self,
        id: &CommandId,
    ) -> Result<Option<live_quiz_game_engine::rounds::RoundEvent>, Self::Error> {
        Ok(self
            .rounds
            .iter()
            .find(|r| r.cause().command_id() == Some(id))
            .cloned())
    }
    fn load_round_question(
        &mut self,
        session: &SessionSnapshot,
        requested: Option<&live_quiz_domain::QuestionId>,
    ) -> Result<live_quiz_domain::Question, Self::Error> {
        self.questions
            .iter()
            .find(|q| {
                q.is_enabled()
                    && requested.is_none_or(|id| id == q.id())
                    && !self.rounds.iter().any(|r| {
                        r.checkpoint().session_id() == session.session_id()
                            && r.checkpoint().question().id() == q.id()
                    })
            })
            .cloned()
            .ok_or_else(|| io::Error::other("questions exhausted"))
    }
    fn commit_round_event(
        &mut self,
        event: &live_quiz_game_engine::rounds::RoundEvent,
        _: Option<&live_quiz_domain::repository::RoundSettlement>,
    ) -> Result<live_quiz_game_engine::rounds::RoundOutcome, Self::Error> {
        if self.fail.get() {
            return Err(io::Error::other("injected round store failure"));
        }
        event
            .validate_after(
                self.rounds
                    .iter()
                    .rev()
                    .find(|r| r.checkpoint().session_id() == event.checkpoint().session_id())
                    .map(|e| e.checkpoint()),
            )
            .map_err(io::Error::other)?;
        self.rounds.push(event.clone());
        Ok(live_quiz_game_engine::rounds::RoundOutcome {
            event: event.clone(),
            was_replayed: false,
        })
    }
}
