use super::*;

#[test]
fn failure_at_metadata_audit_or_final_write_rolls_back_and_keeps_engine_state() -> TestResult {
    for trigger in [
        "CREATE TRIGGER fail_session BEFORE UPDATE ON live_sessions BEGIN SELECT RAISE(ABORT,'injected'); END;",
        "CREATE TRIGGER fail_session BEFORE INSERT ON session_audit WHEN NEW.session_revision=2 BEGIN SELECT RAISE(ABORT,'injected'); END;",
        "CREATE TRIGGER fail_session BEFORE INSERT ON session_final_snapshots BEGIN SELECT RAISE(ABORT,'injected'); END;",
    ] {
        let database = LocalDatabase::in_memory()?;
        seed_pack(&database)?;
        let mut engine = SessionEngine::open(database)?;
        engine.execute(start("session-1")?, time()?)?;
        let database = engine.into_store();
        database.connection.execute_batch(trigger)?;
        let mut engine = SessionEngine::open(database)?;
        let before = engine.snapshot();
        assert!(engine.execute(abort("session-1")?, time()?).is_err());
        assert_eq!(engine.snapshot(), before);
        let database = engine.into_store();
        assert_eq!(count(&database, "session_audit")?, 1);
        assert_eq!(count(&database, "session_final_snapshots")?, 0);
        database
            .connection
            .execute_batch("DROP TRIGGER fail_session")?;
        let mut engine = SessionEngine::open(database)?;
        assert_eq!(engine.snapshot(), before);
        engine.execute(abort("session-1")?, time()?)?;
        assert_eq!(count(&engine.into_store(), "session_final_snapshots")?, 1);
    }
    Ok(())
}

#[test]
fn session_crash_child() -> TestResult {
    let Some(path) = std::env::var_os("LQS_SESSION_CRASH_DATABASE") else {
        return Ok(());
    };
    let mut engine = SessionEngine::open(LocalDatabase::open(path)?)?;
    engine.execute(abort("session-1")?, time()?)?;
    Err("lifecycle fault injection did not exit".into())
}

#[test]
fn process_exit_between_session_writes_never_leaves_half_abort_and_can_retry() -> TestResult {
    for phase in ["metadata", "audit", "final"] {
        let directory = tempfile::tempdir()?;
        let path = directory.path().join("session-crash.sqlite");
        let before;
        {
            let database = LocalDatabase::open(&path)?;
            seed_pack(&database)?;
            let mut engine = SessionEngine::open(database)?;
            engine.execute(start("session-1")?, time()?)?;
            before = engine.snapshot();
        }
        let output = std::process::Command::new(std::env::current_exe()?)
            .args([
                "--exact",
                "tests::sessions::durability::session_crash_child",
                "--nocapture",
            ])
            .env("LQS_SESSION_CRASH_DATABASE", &path)
            .env("LQS_SESSION_CRASH_PHASE", phase)
            .output()?;
        assert_eq!(
            output.status.code(),
            Some(74),
            "{phase}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let database = LocalDatabase::open(&path)?;
        assert_eq!(count(&database, "session_audit")?, 1);
        assert_eq!(count(&database, "session_final_snapshots")?, 0);
        let mut engine = SessionEngine::open(database)?;
        assert_eq!(engine.snapshot(), before);
        engine.execute(abort("session-1")?, time()?)?;
        assert_eq!(count(&engine.into_store(), "session_final_snapshots")?, 1);
    }
    Ok(())
}
