use super::*;

#[test]
fn cancel_voice_rolls_back_atomically_then_replays_after_database_reopen() -> TestResult {
    for trigger in [
        "CREATE TRIGGER fail_cancel BEFORE UPDATE ON voice_jobs BEGIN SELECT RAISE(ABORT,'injected'); END;",
        "CREATE TRIGGER fail_cancel BEFORE INSERT ON round_audit BEGIN SELECT RAISE(ABORT,'injected'); END;",
        "CREATE TRIGGER fail_cancel BEFORE INSERT ON runtime_snapshots BEGIN SELECT RAISE(ABORT,'injected'); END;",
    ] {
        let directory = tempfile::tempdir()?;
        let path = directory.path().join("cancel.sqlite");
        let database = LocalDatabase::open(&path)?;
        seed_pack(&database)?;
        let mut engine = open_round(database)?;
        engine.admit_answer(answer()?, &clock(0)?.epoch)?;
        score(&mut engine)?;
        let before = engine.snapshot();
        let observer = LocalDatabase::open(&path)?;
        observer.connection.execute_batch(trigger)?;
        let cancel = RoundCommand::CancelVoice {
            command_id: CommandId::new("cancel-voice")?,
            session_id: SessionId::new("session-1")?,
            round_id: RoundId::new("round-1")?,
        };
        assert!(
            engine
                .execute_round(cancel.clone(), clock(13002)?, timing()?)
                .is_err()
        );
        assert_eq!(engine.snapshot(), before);
        assert_eq!(count(&observer, "round_audit")?, 5);
        let status: String =
            observer
                .connection
                .query_row("SELECT status FROM voice_jobs", [], |row| row.get(0))?;
        assert_eq!(status, "queued");
        observer
            .connection
            .execute_batch("DROP TRIGGER fail_cancel")?;
        let cancelled = engine.execute_round(cancel.clone(), clock(13002)?, timing()?)?;
        let snapshot = engine.snapshot();
        drop(engine);
        let mut reopened = SessionEngine::open(LocalDatabase::open(&path)?)?;
        let retried = reopened.execute_round(cancel, clock(1)?, timing()?)?;
        assert!(retried.was_replayed);
        assert_eq!(retried.event, cancelled.event);
        assert_eq!(reopened.snapshot(), snapshot);
        assert_eq!(count(&observer, "round_audit")?, 6);
        assert_eq!(count(&observer, "voice_jobs")?, 1);
        assert_eq!(count(&observer, "round_results")?, 1);
    }
    Ok(())
}

#[test]
fn failed_score_rolls_back_result_voice_projection_and_audit_and_retries() -> TestResult {
    for trigger in [
        "CREATE TRIGGER fail_round BEFORE INSERT ON round_results BEGIN SELECT RAISE(ABORT,'injected'); END;",
        "CREATE TRIGGER fail_round BEFORE INSERT ON voice_jobs BEGIN SELECT RAISE(ABORT,'injected'); END;",
        "CREATE TRIGGER fail_round BEFORE INSERT ON round_audit WHEN NEW.round_sequence=5 BEGIN SELECT RAISE(ABORT,'injected'); END;",
    ] {
        let directory = tempfile::tempdir()?;
        let path = directory.path().join("score-fault.sqlite");
        let database = LocalDatabase::open(&path)?;
        seed_pack(&database)?;
        database.connection.execute_batch(trigger)?;
        let mut engine = open_round(database)?;
        engine.admit_answer(answer()?, &clock(0)?.epoch)?;
        close(&mut engine)?;
        let before = engine.snapshot();
        assert!(engine.poll_round(clock(13001)?).is_err());
        assert_eq!(engine.snapshot(), before);
        let observer = LocalDatabase::open(&path)?;
        assert_eq!(count(&observer, "round_audit")?, 4);
        for table in ["round_results", "event_log", "voice_jobs"] {
            assert_eq!(count(&observer, table)?, 0, "{table}");
        }
        observer
            .connection
            .execute_batch("DROP TRIGGER fail_round")?;
        drop(observer);
        engine.poll_round(clock(13001)?)?;
        assert_eq!(
            engine
                .snapshot()
                .ok_or("missing snapshot")?
                .leaderboard()
                .participants[0]
                .total_score
                .get(),
            150
        );
        assert_eq!(count(&engine.into_store(), "round_results")?, 1);
    }
    Ok(())
}

#[test]
fn round_crash_child() -> TestResult {
    let Some(path) = std::env::var_os("LQS_ROUND_CRASH_DATABASE") else {
        return Ok(());
    };
    let mut engine = SessionEngine::open(LocalDatabase::open(path)?)?;
    // Recovery cannot score missing answers. Abort is the safe transactional stop path.
    engine.execute(abort("session-1")?, time()?)?;
    Err("round fault injection did not exit".into())
}

#[test]
fn abort_crash_across_round_writes_preserves_both_streams_and_can_retry() -> TestResult {
    for phase in ["projection", "settlement", "voice", "audit"] {
        let directory = tempfile::tempdir()?;
        let path = directory.path().join("round-crash.sqlite");
        {
            let database = LocalDatabase::open(&path)?;
            seed_pack(&database)?;
            let engine = open_round(database)?;
            drop(engine);
        }
        let output = std::process::Command::new(std::env::current_exe()?)
            .args([
                "--exact",
                "tests::rounds::durability::round_crash_child",
                "--nocapture",
            ])
            .env("LQS_ROUND_CRASH_DATABASE", &path)
            .env("LQS_ROUND_CRASH_PHASE", phase)
            .output()?;
        assert_eq!(
            output.status.code(),
            Some(75),
            "{phase}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let database = LocalDatabase::open(&path)?;
        assert_eq!(count(&database, "round_audit")?, 3);
        assert_eq!(count(&database, "session_audit")?, 1);
        assert_eq!(count(&database, "session_final_snapshots")?, 0);
        let mut engine = SessionEngine::open(database)?;
        engine.execute(abort("session-1")?, time()?)?;
        assert_eq!(count(&engine.into_store(), "round_audit")?, 4);
    }
    Ok(())
}

#[test]
fn scoring_crash_child() -> TestResult {
    let Some(path) = std::env::var_os("LQS_SCORE_CRASH_DATABASE") else {
        return Ok(());
    };
    let mut engine = open_round(LocalDatabase::open(path)?)?;
    engine.admit_answer(answer()?, &clock(0)?.epoch)?;
    score(&mut engine)?;
    Err("score crash injection did not exit".into())
}

#[test]
fn scoring_process_exit_never_leaves_partial_award_receipt_voice_or_audit() -> TestResult {
    for phase in ["projection", "settlement", "voice", "audit"] {
        let directory = tempfile::tempdir()?;
        let path = directory.path().join("scoring-crash.sqlite");
        {
            let database = LocalDatabase::open(&path)?;
            seed_pack(&database)?;
        }
        let output = std::process::Command::new(std::env::current_exe()?)
            .args([
                "--exact",
                "tests::rounds::durability::scoring_crash_child",
                "--nocapture",
            ])
            .env("LQS_SCORE_CRASH_DATABASE", &path)
            .env("LQS_ROUND_CRASH_PHASE", phase)
            .env("LQS_ROUND_CRASH_KIND", "round_scored")
            .output()?;
        assert_eq!(
            output.status.code(),
            Some(75),
            "{phase}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let database = LocalDatabase::open(&path)?;
        assert_eq!(count(&database, "round_audit")?, 4);
        for table in ["round_results", "event_log", "voice_jobs"] {
            assert_eq!(count(&database, table)?, 0, "{phase} {table}");
        }
        let mut engine = SessionEngine::open(database)?;
        assert!(engine.needs_round_recovery());
        assert!(engine.poll_round(clock(14000)?).is_err());
        engine.execute(abort("session-1")?, time()?)?;
    }
    Ok(())
}
