use super::*;
use crate::PersistenceError;

#[test]
fn snapshot_plus_tail_replays_identically_after_restart_and_retry() -> TestResult {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("recovery.sqlite");
    let mut board = Leaderboard::new();
    let first = settlement("round-1", &mut board)?;
    let second = settlement("round-2", &mut board)?;
    {
        let mut database = LocalDatabase::open(&path)?;
        seed_session(&database)?;
        seed_second_round(&database)?;
        database.commit_round(&first)?;
        assert_eq!(
            database.checkpoint_session(&session_id()?, &epoch()?)?,
            CheckpointWrite::Stored(sequence(1)?)
        );
        database.commit_round(&second)?;
    }
    let mut database = LocalDatabase::open(&path)?;
    let report = database.recover_session(&session_id()?)?;
    assert_eq!(
        report
            .snapshot
            .as_ref()
            .map(|snapshot| snapshot.state.last_event_sequence()),
        Some(sequence(1)?)
    );
    assert_eq!(report.state.last_event_sequence(), sequence(2)?);
    assert_eq!(report.state.leaderboard(), &board.snapshot());
    assert_eq!(
        database.commit_round(&first)?,
        live_quiz_domain::repository::SettlementCommit::AlreadyCommitted
    );
    assert_eq!(database.recover_session(&session_id()?)?, report);
    assert_eq!(
        database.checkpoint_session(&session_id()?, &epoch()?)?,
        CheckpointWrite::Stored(sequence(2)?)
    );
    assert_eq!(
        database.checkpoint_session(&session_id()?, &epoch()?)?,
        CheckpointWrite::AlreadyStored(sequence(2)?)
    );
    assert_eq!(
        database.recover_session(&session_id()?)?.state,
        report.state
    );
    Ok(())
}

#[test]
fn checkpoint_insert_failure_leaves_no_partial_checkpoint_or_event() -> TestResult {
    let mut database = LocalDatabase::in_memory()?;
    two_rounds(&mut database)?;
    let before = database.recover_session(&session_id()?)?;
    database.connection.execute_batch("CREATE TRIGGER reject_snapshot BEFORE INSERT ON snapshots BEGIN SELECT RAISE(ABORT,'injected'); END;")?;
    assert!(matches!(
        database.checkpoint_session(&session_id()?, &epoch()?),
        Err(PersistenceError::Sqlite { .. })
    ));
    assert_eq!(database.recover_session(&session_id()?)?, before);
    database
        .connection
        .execute_batch("DROP TRIGGER reject_snapshot")?;
    assert_eq!(
        database.checkpoint_session(&session_id()?, &epoch()?)?,
        CheckpointWrite::Stored(sequence(1)?)
    );
    Ok(())
}

#[test]
fn concurrent_checkpoint_and_settlement_share_a_consistent_head() -> TestResult {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("concurrent.sqlite");
    let mut first_connection = LocalDatabase::open(&path)?;
    seed_session(&first_connection)?;
    seed_second_round(&first_connection)?;
    let mut board = Leaderboard::new();
    let first = settlement("round-1", &mut board)?;
    let second = settlement("round-2", &mut board)?;
    first_connection.commit_round(&first)?;
    let mut second_connection = LocalDatabase::open(&path)?;
    let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
    let writer_barrier = barrier.clone();
    let writer = std::thread::spawn(move || {
        writer_barrier.wait();
        first_connection.commit_round(&second)
    });
    let checkpoint = std::thread::spawn(move || {
        barrier.wait();
        second_connection.checkpoint_session(
            &SessionId::new("session-1").map_err(|source| PersistenceError::Replay { source })?,
            &ClockEpochId::new("runtime-1")
                .map_err(|source| PersistenceError::Replay { source })?,
        )
    });
    writer.join().map_err(|_| "settlement writer panicked")??;
    checkpoint
        .join()
        .map_err(|_| "checkpoint writer panicked")??;
    let mut database = LocalDatabase::open(&path)?;
    let report = database.recover_session(&session_id()?)?;
    assert_eq!(report.state.leaderboard(), &board.snapshot());
    assert_eq!(report.state.last_event_sequence(), sequence(2)?);
    assert!(report.rejected_snapshots.is_empty());
    assert!(report.snapshot.is_some());
    Ok(())
}

#[test]
fn snapshot_crash_child() -> TestResult {
    let Some(path) = std::env::var_os("LQS_SNAPSHOT_CRASH_DATABASE") else {
        return Ok(());
    };
    let mut database = LocalDatabase::open(path)?;
    database.checkpoint_session(&session_id()?, &epoch()?)?;
    Err("snapshot fault injection did not exit".into())
}

#[test]
fn process_exit_before_checkpoint_commit_keeps_previous_snapshot() -> TestResult {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("snapshot-crash.sqlite");
    let mut board = Leaderboard::new();
    let first = settlement("round-1", &mut board)?;
    let second = settlement("round-2", &mut board)?;
    {
        let mut database = LocalDatabase::open(&path)?;
        seed_session(&database)?;
        seed_second_round(&database)?;
        database.commit_round(&first)?;
        database.checkpoint_session(&session_id()?, &epoch()?)?;
        database.commit_round(&second)?;
    }
    let output = std::process::Command::new(std::env::current_exe()?)
        .args([
            "--exact",
            "tests::recovery::restart::snapshot_crash_child",
            "--nocapture",
        ])
        .env("LQS_SNAPSHOT_CRASH_DATABASE", &path)
        .env("LQS_SNAPSHOT_CRASH", "before_commit")
        .output()?;
    assert_eq!(output.status.code(), Some(72));
    let mut database = LocalDatabase::open(&path)?;
    let report = database.recover_session(&session_id()?)?;
    assert_eq!(
        report
            .snapshot
            .as_ref()
            .map(|snapshot| snapshot.snapshot_version),
        Some(sequence(1)?)
    );
    assert_eq!(report.state.leaderboard(), &board.snapshot());
    assert_eq!(
        database.checkpoint_session(&session_id()?, &epoch()?)?,
        CheckpointWrite::Stored(sequence(2)?)
    );
    Ok(())
}
