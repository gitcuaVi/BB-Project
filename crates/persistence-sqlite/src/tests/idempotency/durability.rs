use super::*;
use crate::privacy::{RetentionBatchSize, RetentionPolicy, RetentionTime};

#[test]
fn concurrent_claimers_have_one_winner() -> TestResult {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("race.sqlite");
    let database = LocalDatabase::open(&path)?;
    seed_pack(&database)?;
    let mut engine = SessionEngine::open(database)?;
    engine.execute(start("session-1")?, time()?)?;
    let claim = claim(&engine.snapshot().ok_or("snapshot")?)?;
    let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
    let mut workers = Vec::new();
    for _ in 0..2 {
        let claim = claim.clone();
        let barrier = barrier.clone();
        let path = path.clone();
        workers.push(std::thread::spawn(
            move || -> Result<EventClaimOutcome, PersistenceError> {
                let mut database = LocalDatabase::open(path)?;
                barrier.wait();
                database.claim_platform_event(&claim)
            },
        ));
    }
    let mut claimed = 0;
    for worker in workers {
        let outcome = worker.join().map_err(|_| "claim thread failed")??;
        if outcome == EventClaimOutcome::Claimed {
            claimed += 1;
        }
    }
    assert_eq!(claimed, 1);
    assert_eq!(count(&LocalDatabase::open(&path)?, "platform_events")?, 1);
    Ok(())
}

#[test]
fn retention_keeps_live_identities_and_expires_terminal_receipts_together() -> TestResult {
    let database = LocalDatabase::in_memory()?;
    seed_pack(&database)?;
    let mut engine = opened(database)?;
    let mut ingress = queue("session-1")?;
    enqueue(&mut ingress, &engine, 3000, "lighter")?;
    ingress.process_next(&mut engine)?;
    let mut database = engine.into_store();
    database.set_retention_policy(RetentionPolicy::new(0, 0)?)?;
    let now = RetentionTime::from_unix_seconds(1_794_787_200)?;
    assert_eq!(
        database
            .purge_expired_sessions(now, RetentionBatchSize::new(10)?)?
            .deleted_sessions,
        0
    );
    assert_eq!(count(&database, "platform_events")?, 1);
    let mut engine = SessionEngine::open(database)?;
    engine.execute(abort("session-1")?, time()?)?;
    let mut database = engine.into_store();
    assert_eq!(
        database
            .purge_expired_sessions(now, RetentionBatchSize::new(10)?)?
            .deleted_sessions,
        1
    );
    for table in [
        "session_audit",
        "round_audit",
        "platform_events",
        "session_final_snapshots",
    ] {
        assert_eq!(count(&database, table)?, 0);
    }
    let mut engine = SessionEngine::open(database)?;
    assert_eq!(
        engine.registered_command(&CommandId::new("session-1")?)?,
        None
    );
    engine.execute(start("session-2")?, time()?)?;
    let claim = claim(&engine.snapshot().ok_or("snapshot")?)?;
    let mut database = engine.into_store();
    assert_eq!(
        database.claim_platform_event(&claim)?,
        EventClaimOutcome::Claimed
    );
    Ok(())
}

#[test]
fn event_claim_crash_child() -> TestResult {
    let Some(path) = std::env::var_os("LQS_EVENT_CLAIM_CHILD_DB") else {
        return Ok(());
    };
    let mut database = LocalDatabase::open(path)?;
    let snapshot = database.load_open_session()?.ok_or("snapshot")?;
    database.claim_platform_event(&claim(&snapshot)?)?;
    Err("claim crash injection did not exit".into())
}

#[test]
fn process_exit_before_claim_commit_rolls_back_then_retry_succeeds() -> TestResult {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("crash.sqlite");
    let database = LocalDatabase::open(&path)?;
    seed_pack(&database)?;
    let mut engine = SessionEngine::open(database)?;
    engine.execute(start("session-1")?, time()?)?;
    let claim = claim(&engine.snapshot().ok_or("snapshot")?)?;
    drop(engine);
    let status = std::process::Command::new(std::env::current_exe()?)
        .args([
            "--exact",
            "tests::idempotency::durability::event_claim_crash_child",
            "--nocapture",
        ])
        .env("LQS_EVENT_CLAIM_CHILD_DB", &path)
        .env("LQS_EVENT_CLAIM_CRASH", "before_commit")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()?;
    assert_eq!(status.code(), Some(76));
    let mut database = LocalDatabase::open(&path)?;
    assert_eq!(count(&database, "platform_events")?, 0);
    assert_eq!(
        database.claim_platform_event(&claim)?,
        EventClaimOutcome::Claimed
    );
    assert_eq!(
        database.claim_platform_event(&claim)?,
        EventClaimOutcome::Duplicate
    );
    Ok(())
}

#[test]
fn claim_committed_before_crash_is_not_reapplied_from_a_replayed_payload() -> TestResult {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("claimed-before-dispatch.sqlite");
    let database = LocalDatabase::open(&path)?;
    seed_pack(&database)?;
    let engine = opened(database)?;
    let claim = claim(&engine.snapshot().ok_or("snapshot")?)?;
    let mut database = engine.into_store();
    // Model a crash between durable identity and in-memory answer admission.
    assert_eq!(
        database.claim_platform_event(&claim)?,
        EventClaimOutcome::Claimed
    );
    drop(database);
    let mut engine = SessionEngine::open(LocalDatabase::open(&path)?)?;
    assert!(engine.needs_round_recovery());
    let mut ingress = queue("session-1")?;
    enqueue(&mut ingress, &engine, 9000, "lighter")?;
    assert_eq!(
        ingress.process_next(&mut engine)?,
        Some(RoutedEvent::DuplicateEvent)
    );
    // Identity persistence is at-most-once admission, not answer recovery/exactly-once scoring.
    assert!(engine.poll_round(clock(13001)?).is_err());
    engine.execute(abort("session-1")?, time()?)?;
    assert!(
        engine
            .snapshot()
            .ok_or("snapshot")?
            .leaderboard()
            .participants
            .is_empty()
    );
    Ok(())
}
