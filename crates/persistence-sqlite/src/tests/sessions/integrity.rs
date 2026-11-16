use super::*;

#[test]
fn rejects_unready_missing_invalid_or_disabled_content_without_starting() -> TestResult {
    for mutation in [
        "UPDATE content_packages SET status='revoked'",
        "UPDATE questions SET question_json='{}'",
        "UPDATE questions SET question_json=json_set(question_json,'$.is_enabled',json('false'))",
    ] {
        let database = LocalDatabase::in_memory()?;
        seed_pack(&database)?;
        database.connection.execute_batch(mutation)?;
        let mut engine = SessionEngine::open(database)?;
        assert!(engine.execute(start("session-1")?, time()?).is_err());
        assert!(engine.snapshot().is_none());
        let database = engine.into_store();
        assert_eq!(count(&database, "live_sessions")?, 0);
        assert_eq!(count(&database, "session_audit")?, 0);
    }
    Ok(())
}

#[test]
fn stale_engine_cannot_overwrite_newer_lifecycle_revision() -> TestResult {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("stale.sqlite");
    let database = LocalDatabase::open(&path)?;
    seed_pack(&database)?;
    let mut first = SessionEngine::open(database)?;
    first.execute(start("session-1")?, time()?)?;
    let mut second = SessionEngine::open(LocalDatabase::open(&path)?)?;
    first.execute(
        change("pause", "session-1", SessionTransition::Pause)?,
        time()?,
    )?;
    let before = second.snapshot();
    assert!(second.execute(abort("session-1")?, time()?).is_err());
    assert_eq!(second.snapshot(), before);
    let retry = second.execute(start("session-1")?, time()?)?;
    assert!(retry.was_replayed);
    assert_eq!(
        second.snapshot().ok_or("missing session")?.state(),
        SessionState::Paused
    );
    second.execute(abort("session-1")?, time()?)?;
    Ok(())
}

#[test]
fn replay_rejects_audit_or_final_corruption_and_missing_final_snapshot() -> TestResult {
    for mutation in [
        "UPDATE session_audit SET checksum_sha256=printf('%064d',0)",
        "DELETE FROM session_final_snapshots",
        "UPDATE session_final_snapshots SET checksum_sha256=printf('%064d',0)",
        "UPDATE session_audit SET schema_version=2",
        "UPDATE live_sessions SET session_state='completed'",
        "DELETE FROM session_audit WHERE session_revision=1",
    ] {
        let database = LocalDatabase::in_memory()?;
        seed_pack(&database)?;
        let mut engine = SessionEngine::open(database)?;
        engine.execute(start("session-1")?, time()?)?;
        engine.execute(abort("session-1")?, time()?)?;
        let mut database = engine.into_store();
        database.connection.execute_batch(mutation)?;
        assert!(
            database
                .find_session_command(&CommandId::new("abort")?)
                .is_err(),
            "accepted {mutation}"
        );
    }
    Ok(())
}

#[test]
fn retained_legacy_unfinished_session_blocks_engine_without_inventing_history() -> TestResult {
    let database = LocalDatabase::in_memory()?;
    seed_session(&database)?;
    assert!(SessionEngine::open(database).is_err());
    Ok(())
}

#[test]
fn lifecycle_migration_rollback_and_failure_preserve_existing_sessions() -> TestResult {
    let mut database = LocalDatabase::in_memory()?;
    database.migrate_to(3)?;
    seed_session(&database)?;
    database
        .connection
        .execute_batch("CREATE TABLE session_final_snapshots(collision TEXT)")?;
    assert!(database.migrate_to(4).is_err());
    assert_eq!(database.schema_version()?, 3);
    assert!(!super::super::table_exists(
        &database.connection,
        "session_audit"
    )?);
    database
        .connection
        .execute_batch("DROP TABLE session_final_snapshots")?;
    database.migrate_to(4)?;
    assert_eq!(count(&database, "live_sessions")?, 1);
    database.migrate_to(3)?;
    assert_eq!(count(&database, "live_sessions")?, 1);
    database.migrate_to(4)?;
    assert_eq!(count(&database, "session_audit")?, 0);
    Ok(())
}

#[test]
fn lifecycle_rows_are_removed_by_retention_and_full_reset() -> TestResult {
    for reset in [false, true] {
        let database = LocalDatabase::in_memory()?;
        seed_pack(&database)?;
        let mut engine = SessionEngine::open(database)?;
        engine.execute(start("session-1")?, time()?)?;
        engine.execute(abort("session-1")?, time()?)?;
        let mut database = engine.into_store();
        if reset {
            database.delete_all_local_data()?;
        } else {
            database.set_retention_policy(crate::privacy::RetentionPolicy::new(0, 0)?)?;
            database.purge_expired_sessions(
                crate::privacy::RetentionTime::from_unix_seconds(1_794_787_200)?,
                crate::privacy::RetentionBatchSize::new(1)?,
            )?;
        }
        assert_eq!(count(&database, "session_audit")?, 0);
        assert_eq!(count(&database, "session_final_snapshots")?, 0);
    }
    Ok(())
}
