use super::*;

#[test]
fn retention_respects_fractional_cutoff_and_live_session_guards() -> TestResult {
    let mut database = LocalDatabase::in_memory()?;
    seed_session(&database)?;
    database.set_retention_policy(RetentionPolicy::new(0, 24)?)?;
    database.connection.execute(
        "UPDATE live_sessions SET ended_at='2026-11-14T00:00:00.000Z'",
        [],
    )?;
    for (id, state, ended) in [
        ("old", "completed", Some("2026-11-14T00:00:00.000Z")),
        ("boundary", "aborted", Some("2026-11-15T00:00:00.000Z")),
        (
            "one-ms-newer",
            "completed",
            Some("2026-11-15T00:00:00.001Z"),
        ),
        ("paused", "paused", Some("2026-11-14T00:00:00.000Z")),
        ("future", "completed", Some("2026-11-17T00:00:00.000Z")),
        ("missing-ended", "completed", None),
        ("invalid-ended", "aborted", Some("not-a-valid-utc-dateZ")),
    ] {
        add_session(&database, id, state, ended)?;
    }
    let first = database.purge_expired_sessions(now()?, batch(1)?)?;
    assert_eq!(first.deleted_sessions, 1);
    assert!(first.has_more_expired_sessions);
    let second = database.purge_expired_sessions(now()?, batch(1)?)?;
    assert_eq!(second.deleted_sessions, 1);
    assert!(!second.has_more_expired_sessions);
    assert_eq!(
        database
            .purge_expired_sessions(now()?, batch(100)?)?
            .deleted_sessions,
        0
    );
    assert_eq!(count(&database, "live_sessions")?, 6);
    assert!(
        database
            .recover_session(&session_id()?)?
            .state
            .results()
            .is_empty()
    );
    Ok(())
}

#[test]
fn zero_window_expires_only_terminal_sessions_and_clock_before_window_retains_history() -> TestResult
{
    let mut database = LocalDatabase::in_memory()?;
    seed_history(&mut database)?;
    database.set_retention_policy(RetentionPolicy::new(8760, 720)?)?;
    assert_eq!(
        database
            .purge_expired_sessions(RetentionTime::from_unix_seconds(1)?, batch(10)?)?
            .deleted_sessions,
        0
    );
    database.set_retention_policy(RetentionPolicy::new(8760, 0)?)?;
    assert_eq!(
        database
            .purge_expired_sessions(now()?, batch(10)?)?
            .deleted_sessions,
        1
    );
    assert_eq!(count(&database, "content_packages")?, 1);
    Ok(())
}

#[test]
fn retention_cascades_whole_history_but_survivor_recovery_is_unchanged() -> TestResult {
    let mut database = LocalDatabase::in_memory()?;
    seed_history(&mut database)?;
    add_session(&database, "survivor", "paused", None)?;
    let survivor = SessionId::new("survivor")?;
    let before = database.recover_session(&survivor)?;
    database.set_retention_policy(RetentionPolicy::new(0, 24)?)?;
    assert_eq!(
        database
            .purge_expired_sessions(now()?, batch(10)?)?
            .deleted_sessions,
        1
    );
    for table in [
        "rounds",
        "platform_events",
        "answers",
        "round_results",
        "leaderboard_entries",
        "voice_jobs",
        "event_log",
        "snapshots",
    ] {
        assert_eq!(count(&database, table)?, 0, "{table}");
    }
    assert_eq!(database.recover_session(&survivor)?, before);
    assert_eq!(count(&database, "content_packages")?, 1);
    Ok(())
}

#[test]
fn failed_batch_rolls_back_all_sessions_and_can_retry() -> TestResult {
    let mut database = LocalDatabase::in_memory()?;
    seed_history(&mut database)?;
    add_session(
        &database,
        "second",
        "completed",
        Some("2026-11-15T00:00:00.000Z"),
    )?;
    database.set_retention_policy(RetentionPolicy::new(0, 24)?)?;
    let before = database.recover_session(&session_id()?)?;
    database.connection.execute_batch("CREATE TRIGGER fail_retention BEFORE DELETE ON live_sessions WHEN OLD.session_id='session-1' BEGIN SELECT RAISE(ABORT,'injected'); END;")?;
    assert!(matches!(
        database.purge_expired_sessions(now()?, batch(10)?),
        Err(PersistenceError::Sqlite { .. })
    ));
    assert_eq!(count(&database, "live_sessions")?, 2);
    assert_eq!(database.recover_session(&session_id()?)?, before);
    database
        .connection
        .execute_batch("DROP TRIGGER fail_retention")?;
    assert_eq!(
        database
            .purge_expired_sessions(now()?, batch(10)?)?
            .deleted_sessions,
        2
    );
    Ok(())
}

#[test]
fn concurrent_batches_delete_expired_sessions_once_and_restart_is_safe() -> TestResult {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("retention.sqlite");
    let mut first = LocalDatabase::open(&path)?;
    seed_history(&mut first)?;
    add_session(
        &first,
        "second",
        "aborted",
        Some("2026-11-15T00:00:00.000Z"),
    )?;
    first.set_retention_policy(RetentionPolicy::new(0, 24)?)?;
    let second = LocalDatabase::open(&path)?;
    let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
    let mut threads = Vec::new();
    for mut database in [first, second] {
        let barrier = barrier.clone();
        threads.push(std::thread::spawn(move || {
            barrier.wait();
            database.purge_expired_sessions(
                RetentionTime::from_unix_seconds(1_794_787_200)
                    .map_err(|source| PersistenceError::PrivacyValidation { source })?,
                RetentionBatchSize::new(1)
                    .map_err(|source| PersistenceError::PrivacyValidation { source })?,
            )
        }));
    }
    let mut deleted = 0;
    for thread in threads {
        deleted += thread
            .join()
            .map_err(|_| "retention worker panicked")??
            .deleted_sessions;
    }
    assert_eq!(deleted, 2);
    let mut database = LocalDatabase::open(path)?;
    assert_eq!(
        database
            .purge_expired_sessions(now()?, batch(10)?)?
            .deleted_sessions,
        0
    );
    assert_eq!(count(&database, "live_sessions")?, 0);
    Ok(())
}
