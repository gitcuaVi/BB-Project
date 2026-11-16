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
        total_questions_count: 1,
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
    pub pin: PinnedGamePack,
    pub events: Vec<SessionEvent>,
    pub fail: Rc<Cell<bool>>,
}
impl MemoryStore {
    pub fn new() -> TestResult<Self> {
        Ok(Self {
            pin: pin()?,
            events: Vec::new(),
            fail: Rc::new(Cell::new(false)),
        })
    }
}
impl SessionStore for MemoryStore {
    type Error = io::Error;
    fn load_open_session(&mut self) -> Result<Option<SessionSnapshot>, Self::Error> {
        Ok(self
            .events
            .last()
            .filter(|event| !event.snapshot().state().is_terminal())
            .map(|event| event.snapshot().clone()))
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
        self.events.push(event.clone());
        Ok(SessionOutcome {
            event: event.clone(),
            was_replayed: false,
        })
    }
}
