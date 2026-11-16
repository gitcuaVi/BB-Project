mod durability;
mod integrity;

use super::{TestResult, seed_session};
use crate::{LocalDatabase, PersistenceError};
use live_quiz_domain::{DisplayName, Participant, ParticipantKey, Platform, SessionId, UserId};
use live_quiz_game_engine::*;

pub(super) fn time() -> Result<SessionTime, live_quiz_domain::ValidationError> {
    SessionTime::from_unix_millis(1_794_787_200_000)
}
pub(super) fn start(id: &str) -> Result<SessionCommand, live_quiz_domain::ValidationError> {
    Ok(SessionCommand::Start {
        command_id: CommandId::new(id)?,
        game_pack_id: GamePackId::new("pack-1")?,
        game_pack_version: PackVersion::new("1.0.0")?,
    })
}
pub(super) fn change(
    id: &str,
    session: &str,
    transition: SessionTransition,
) -> Result<SessionCommand, live_quiz_domain::ValidationError> {
    Ok(SessionCommand::Transition {
        command_id: CommandId::new(id)?,
        session_id: SessionId::new(session)?,
        expected_state: None,
        transition,
    })
}
pub(super) fn abort(id: &str) -> Result<SessionCommand, live_quiz_domain::ValidationError> {
    change(
        "abort",
        id,
        SessionTransition::Abort {
            reason_code: AbortReason::OperatorRequested,
        },
    )
}
pub(super) fn seed_pack(database: &LocalDatabase) -> TestResult {
    seed_session(database)?;
    database
        .connection
        .execute("DELETE FROM live_sessions", [])?;
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../../contracts/fixtures/game-pack-content/valid/mixed-question-types.json"
    ))?;
    let mut question = fixture["message"]["questions"][0].clone();
    question["question_id"] = "question-1".into();
    database.connection.execute(
        "UPDATE questions SET question_json=?1",
        [serde_json::to_string(&question)?],
    )?;
    Ok(())
}
pub(super) fn count(database: &LocalDatabase, table: &str) -> rusqlite::Result<i64> {
    database
        .connection
        .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |row| {
            row.get(0)
        })
}

#[test]
fn persists_lifecycle_pin_and_registry_then_restores_without_emitting_transition() -> TestResult {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("lifecycle.sqlite");
    let database = LocalDatabase::open(&path)?;
    seed_pack(&database)?;
    let mut engine = SessionEngine::open(database)?;
    engine.execute(start("session-1")?, time()?)?;
    engine.record_participant(&Participant::new(
        ParticipantKey {
            platform: Platform::Simulator,
            user_id: UserId::new("viewer")?,
        },
        DisplayName::new("Viewer")?,
        None,
    ))?;
    engine.execute(
        change("pause", "session-1", SessionTransition::Pause)?,
        time()?,
    )?;
    let before = engine.snapshot().ok_or("missing session")?;
    let database = engine.into_store();
    assert_eq!(count(&database, "session_audit")?, 2);
    assert_eq!(count(&database, "event_log")?, 0);
    database
        .connection
        .execute("UPDATE game_packs SET title='Changed cache title'", [])?;
    drop(database);
    let mut engine = SessionEngine::open(LocalDatabase::open(&path)?)?;
    assert_eq!(engine.snapshot(), Some(before));
    let retry = engine.execute(start("session-1")?, time()?)?;
    assert!(retry.was_replayed);
    engine.execute(
        change("resume", "session-1", SessionTransition::Resume)?,
        time()?,
    )?;
    let final_result = engine.execute(abort("session-1")?, time()?)?;
    let database = engine.into_store();
    assert_eq!(count(&database, "session_audit")?, 4);
    let payload: String = database.connection.query_row(
        "SELECT snapshot_json FROM session_final_snapshots",
        [],
        |row| row.get(0),
    )?;
    assert_eq!(
        serde_json::from_str::<SessionSnapshot>(&payload)?,
        *final_result.event.snapshot()
    );
    let mut restarted = SessionEngine::open(LocalDatabase::open(&path)?)?;
    assert!(restarted.snapshot().is_none());
    assert!(
        restarted
            .execute(abort("session-1")?, time()?)?
            .was_replayed
    );
    restarted.execute(start("session-2")?, time()?)?;
    Ok(())
}

#[test]
fn competing_engine_starts_allow_only_one_open_session() -> TestResult {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("race.sqlite");
    let database = LocalDatabase::open(&path)?;
    seed_pack(&database)?;
    let first = SessionEngine::open(database)?;
    let second = SessionEngine::open(LocalDatabase::open(&path)?)?;
    let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
    let mut threads = Vec::new();
    for (mut engine, id) in [(first, "first"), (second, "second")] {
        let barrier = barrier.clone();
        let command = start(id)?;
        let now = time()?;
        threads.push(std::thread::spawn(move || {
            barrier.wait();
            engine.execute(command, now)
        }));
    }
    let mut successes = 0;
    let mut conflicts = 0;
    for thread in threads {
        match thread.join().map_err(|_| "start worker panicked")? {
            Ok(_) => successes += 1,
            Err(EngineError::Store(PersistenceError::SessionInUse)) => conflicts += 1,
            Err(error) => return Err(error.into()),
        }
    }
    assert_eq!((successes, conflicts), (1, 1));
    let database = LocalDatabase::open(&path)?;
    assert_eq!(count(&database, "live_sessions")?, 1);
    assert_eq!(count(&database, "session_audit")?, 1);
    Ok(())
}

#[test]
fn concurrent_retries_return_one_durable_receipt_even_with_different_receive_times() -> TestResult {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("retry-race.sqlite");
    let database = LocalDatabase::open(&path)?;
    seed_pack(&database)?;
    let first = SessionEngine::open(database)?;
    let second = SessionEngine::open(LocalDatabase::open(&path)?)?;
    let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
    let mut threads = Vec::new();
    for (mut engine, now) in [
        (first, time()?),
        (second, SessionTime::from_unix_millis(1_794_787_201_000)?),
    ] {
        let command = start("session-1")?;
        let barrier = barrier.clone();
        threads.push(std::thread::spawn(move || {
            barrier.wait();
            engine.execute(command, now)
        }));
    }
    let mut outcomes = Vec::new();
    for thread in threads {
        outcomes.push(thread.join().map_err(|_| "retry worker panicked")??);
    }
    assert_eq!(outcomes[0].event, outcomes[1].event);
    assert_eq!(
        outcomes
            .iter()
            .filter(|outcome| outcome.was_replayed)
            .count(),
        1
    );
    let database = LocalDatabase::open(&path)?;
    assert_eq!(count(&database, "session_audit")?, 1);
    Ok(())
}

#[test]
fn complete_from_paused_has_final_snapshot_and_privacy_deletion_cascades_audit() -> TestResult {
    let database = LocalDatabase::in_memory()?;
    seed_pack(&database)?;
    let mut engine = SessionEngine::open(database)?;
    engine.execute(start("session-1")?, time()?)?;
    engine.execute(
        change("pause", "session-1", SessionTransition::Pause)?,
        time()?,
    )?;
    engine.execute(
        change("complete", "session-1", SessionTransition::Complete)?,
        time()?,
    )?;
    let mut database = engine.into_store();
    assert_eq!(count(&database, "session_final_snapshots")?, 1);
    let recovered = live_quiz_domain::recovery::SessionRecoveryRepository::recover_session(
        &mut database,
        &SessionId::new("session-1")?,
    )?;
    assert!(recovered.state.results().is_empty());
    database.delete_local_session(&SessionId::new("session-1")?)?;
    assert_eq!(count(&database, "session_audit")?, 0);
    assert_eq!(count(&database, "session_final_snapshots")?, 0);
    Ok(())
}
