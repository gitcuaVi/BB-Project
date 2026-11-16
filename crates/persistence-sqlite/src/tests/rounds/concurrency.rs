use super::*;
use std::sync::{Arc, Barrier, Condvar, Mutex};

#[derive(Debug)]
struct RacingPrepareStore {
    database: LocalDatabase,
    first_lookup: bool,
    wait_for_commit: bool,
    lookups: Arc<Barrier>,
    committed: Arc<(Mutex<bool>, Condvar)>,
}
impl SessionStore for RacingPrepareStore {
    type Error = crate::PersistenceError;
    fn load_open_session(&mut self) -> Result<Option<SessionSnapshot>, Self::Error> {
        self.database.load_open_session()
    }
    fn load_round_checkpoint(
        &mut self,
        id: &SessionId,
    ) -> Result<Option<RoundCheckpoint>, Self::Error> {
        self.database.load_round_checkpoint(id)
    }
    fn find_session_command(
        &mut self,
        id: &CommandId,
    ) -> Result<Option<SessionEvent>, Self::Error> {
        self.database.find_session_command(id)
    }
    fn load_ready_game_pack(
        &mut self,
        id: &GamePackId,
        version: &PackVersion,
    ) -> Result<PinnedGamePack, Self::Error> {
        self.database.load_ready_game_pack(id, version)
    }
    fn commit_session_event(
        &mut self,
        event: &SessionEvent,
    ) -> Result<SessionOutcome, Self::Error> {
        self.database.commit_session_event(event)
    }
}
impl RoundStore for RacingPrepareStore {
    fn find_round_command(&mut self, id: &CommandId) -> Result<Option<RoundEvent>, Self::Error> {
        let result = self.database.find_round_command(id)?;
        if self.first_lookup {
            self.first_lookup = false;
            self.lookups.wait();
        }
        Ok(result)
    }
    fn load_round_question(
        &mut self,
        session: &SessionSnapshot,
        id: Option<&live_quiz_domain::QuestionId>,
    ) -> Result<live_quiz_domain::Question, Self::Error> {
        if self.wait_for_commit {
            let (lock, signal) = &*self.committed;
            let ready = lock
                .lock()
                .map_err(|_| crate::PersistenceError::SessionConflict)?;
            let (ready, timeout) = signal
                .wait_timeout_while(ready, std::time::Duration::from_secs(10), |ready| !*ready)
                .map_err(|_| crate::PersistenceError::SessionConflict)?;
            if timeout.timed_out() && !*ready {
                return Err(crate::PersistenceError::SessionConflict);
            }
        }
        self.database.load_round_question(session, id)
    }
    fn commit_round_event(
        &mut self,
        event: &RoundEvent,
        settlement: Option<&live_quiz_domain::repository::RoundSettlement>,
    ) -> Result<RoundOutcome, Self::Error> {
        let result = self.database.commit_round_event(event, settlement);
        let (lock, signal) = &*self.committed;
        *lock
            .lock()
            .map_err(|_| crate::PersistenceError::SessionConflict)? = true;
        signal.notify_all();
        result
    }
}

#[test]
fn prepare_retry_racing_with_question_consumption_returns_original_receipt() -> TestResult {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("prepare-race.sqlite");
    let database = LocalDatabase::open(&path)?;
    seed_pack(&database)?;
    let mut engine = SessionEngine::open(database)?;
    engine.execute(start("session-1")?, time()?)?;
    drop(engine);
    let lookups = Arc::new(Barrier::new(2));
    let committed = Arc::new((Mutex::new(false), Condvar::new()));
    let mut threads = Vec::new();
    for wait_for_commit in [false, true] {
        let store = RacingPrepareStore {
            database: LocalDatabase::open(&path)?,
            first_lookup: true,
            wait_for_commit,
            lookups: lookups.clone(),
            committed: committed.clone(),
        };
        let mut engine = SessionEngine::open(store)?;
        threads.push(std::thread::spawn(move || {
            engine.execute_round(
                prepare("round-1").map_err(RoundError::from)?,
                clock(0).map_err(RoundError::from)?,
                timing()?,
            )
        }));
    }
    let mut outcomes = Vec::new();
    for thread in threads {
        outcomes.push(thread.join().map_err(|_| "prepare worker panicked")??);
    }
    assert_eq!(outcomes[0].event, outcomes[1].event);
    assert_eq!(
        outcomes
            .iter()
            .filter(|outcome| outcome.was_replayed)
            .count(),
        1
    );
    let database = LocalDatabase::open(path)?;
    assert_eq!(count(&database, "round_audit")?, 1);
    assert_eq!(count(&database, "rounds")?, 1);
    Ok(())
}
