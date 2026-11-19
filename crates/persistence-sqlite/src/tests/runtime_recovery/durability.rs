use super::*;

#[test]
fn checkpoint_failure_does_not_publish_score_and_retry_commits_once() -> TestResult {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("atomic.sqlite");
    let database = LocalDatabase::open(&path)?;
    seed_pack(&database)?;
    let mut engine = at(database, RoundState::Scoring)?;
    let observer = LocalDatabase::open(&path)?;
    observer.connection.execute_batch("CREATE TRIGGER fail_checkpoint BEFORE INSERT ON runtime_snapshots BEGIN SELECT RAISE(ABORT,'injected'); END;")?;
    assert!(engine.poll_round(clock(13001)?).is_err());
    assert_eq!(
        engine.round_view()?.ok_or("view")?.round_state,
        RoundState::Scoring
    );
    assert_eq!(engine.round_view()?.ok_or("view")?.buffered_answers, 1);
    assert_eq!(count(&observer, "round_results")?, 0);
    assert_eq!(count(&observer, "voice_jobs")?, 0);
    observer
        .connection
        .execute_batch("DROP TRIGGER fail_checkpoint")?;
    engine.poll_round(clock(13001)?)?;
    assert_eq!(count(&observer, "round_results")?, 1);
    assert_eq!(count(&observer, "voice_jobs")?, 1);
    Ok(())
}

#[test]
fn runtime_snapshot_crash_child() -> TestResult {
    let Some(path) = std::env::var_os("LQS_RUNTIME_CHILD_DB") else {
        return Ok(());
    };
    let (mut engine, _) = SessionEngine::restore(LocalDatabase::open(path)?)?;
    engine.continue_recovered(CommandId::new("continue")?)?;
    Err("snapshot crash hook did not exit".into())
}

#[test]
fn process_exit_during_recovery_transition_rolls_back_snapshot_and_round_stop() -> TestResult {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("crash.sqlite");
    let database = LocalDatabase::open(&path)?;
    seed_pack(&database)?;
    let engine = at(database, RoundState::AcceptingAnswers)?;
    drop(engine);
    let status = std::process::Command::new(std::env::current_exe()?)
        .args([
            "--exact",
            "tests::runtime_recovery::durability::runtime_snapshot_crash_child",
            "--nocapture",
        ])
        .env("LQS_RUNTIME_CHILD_DB", &path)
        .env("LQS_RUNTIME_CRASH", "snapshot")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()?;
    assert_eq!(status.code(), Some(77));
    let database = LocalDatabase::open(&path)?;
    assert_eq!(count(&database, "round_audit")?, 3);
    assert_eq!(count(&database, "runtime_snapshots")?, 4);
    let (mut engine, _) = SessionEngine::restore(database)?;
    assert!(engine.needs_round_recovery());
    assert!(
        engine
            .continue_recovered(CommandId::new("continue")?)?
            .is_some()
    );
    Ok(())
}
