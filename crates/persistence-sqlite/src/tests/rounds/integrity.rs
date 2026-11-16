use super::*;

#[test]
fn stale_round_writer_cannot_cross_a_newer_session_or_round_revision() -> TestResult {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("stale-round.sqlite");
    let database = LocalDatabase::open(&path)?;
    seed_pack(&database)?;
    let mut first = SessionEngine::open(database)?;
    first.execute(start("session-1")?, time()?)?;
    let mut second = SessionEngine::open(LocalDatabase::open(&path)?)?;
    first.execute_round(prepare("round-1")?, clock(0)?, timing()?)?;
    assert!(
        second
            .execute(
                change("pause", "session-1", SessionTransition::Pause)?,
                time()?
            )
            .is_err()
    );
    assert!(
        second
            .execute_round(prepare("round-2")?, clock(0)?, timing()?)
            .is_err()
    );
    assert_eq!(
        second.snapshot().ok_or("missing session")?.round_state(),
        RoundState::Idle
    );
    Ok(())
}

#[test]
fn corrupt_round_audit_missing_tail_or_projection_is_rejected() -> TestResult {
    for mutation in [
        "UPDATE round_audit SET checksum_sha256=printf('%064d',0)",
        "UPDATE round_audit SET schema_version=2",
        "DELETE FROM round_audit WHERE round_sequence=2",
        "DELETE FROM round_audit WHERE round_sequence=3",
        "DELETE FROM round_audit",
        "UPDATE rounds SET round_state='idle'",
    ] {
        let database = LocalDatabase::in_memory()?;
        seed_pack(&database)?;
        let engine = open_round(database)?;
        let database = engine.into_store();
        database.connection.execute_batch(mutation)?;
        assert!(
            SessionEngine::open(database).is_err(),
            "accepted {mutation}"
        );
    }
    Ok(())
}

#[test]
fn round_migration_failure_and_rollback_preserve_previous_schema() -> TestResult {
    let mut database = LocalDatabase::in_memory()?;
    database.migrate_to(4)?;
    database
        .connection
        .execute_batch("CREATE TABLE round_audit(collision TEXT)")?;
    assert!(database.migrate_to(5).is_err());
    assert_eq!(database.schema_version()?, 4);
    database
        .connection
        .execute_batch("DROP TABLE round_audit")?;
    database.migrate_to(5)?;
    database.migrate_to(4)?;
    assert!(!super::super::table_exists(
        &database.connection,
        "round_audit"
    )?);
    database.migrate_to(5)?;
    assert_eq!(count(&database, "round_audit")?, 0);
    Ok(())
}

#[test]
fn retention_and_reset_remove_round_audit_with_all_dependent_history() -> TestResult {
    for reset in [false, true] {
        let database = LocalDatabase::in_memory()?;
        seed_pack(&database)?;
        let mut engine = open_round(database)?;
        score(&mut engine)?;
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
        for table in [
            "round_audit",
            "round_results",
            "event_log",
            "voice_jobs",
            "session_audit",
            "session_final_snapshots",
        ] {
            assert_eq!(count(&database, table)?, 0, "{table}");
        }
    }
    Ok(())
}
