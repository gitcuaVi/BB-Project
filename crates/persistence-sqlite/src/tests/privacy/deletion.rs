use super::*;

fn seed_account(database: &LocalDatabase) -> rusqlite::Result<()> {
    database.connection.execute_batch(
        "INSERT INTO cloud_accounts VALUES ('account-1','vault://test-reference');
         INSERT INTO devices VALUES ('device-1','account-1','vault://test-device-reference');
         INSERT INTO sync_checkpoints VALUES ('device-1','content','cursor-1');",
    )
}

#[test]
fn manual_delete_is_idempotent_and_refuses_live_or_paused_sessions() -> TestResult {
    let mut database = LocalDatabase::in_memory()?;
    seed_history(&mut database)?;
    for state in ["active", "paused"] {
        database
            .connection
            .execute("UPDATE live_sessions SET session_state=?1", [state])?;
        assert!(matches!(
            database.delete_local_session(&session_id()?),
            Err(PersistenceError::SessionInUse)
        ));
        assert!(matches!(
            database.delete_all_local_data(),
            Err(PersistenceError::SessionInUse)
        ));
        assert_eq!(count(&database, "round_results")?, 1);
    }
    database
        .connection
        .execute("UPDATE live_sessions SET session_state='aborted'", [])?;
    assert_eq!(
        database.delete_local_session(&session_id()?)?,
        SessionDeletion::Deleted
    );
    assert_eq!(
        database.delete_local_session(&session_id()?)?,
        SessionDeletion::AlreadyAbsent
    );
    assert_eq!(count(&database, "event_log")?, 0);
    assert_eq!(count(&database, "snapshots")?, 0);
    assert_eq!(count(&database, "content_packages")?, 1);
    Ok(())
}

#[test]
fn reset_clears_rows_and_defaults_but_preserves_schema_after_reopen() -> TestResult {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("reset.sqlite");
    {
        let mut database = LocalDatabase::open(&path)?;
        seed_history(&mut database)?;
        seed_account(&database)?;
        database.set_retention_policy(RetentionPolicy::new(24, 48)?)?;
        let result = database.delete_all_local_data()?;
        assert_eq!(
            (
                result.deleted_sessions,
                result.deleted_packages,
                result.deleted_accounts
            ),
            (1, 1, 1)
        );
        let repeated = database.delete_all_local_data()?;
        assert_eq!(
            (
                repeated.deleted_sessions,
                repeated.deleted_packages,
                repeated.deleted_accounts
            ),
            (0, 0, 0)
        );
    }
    let mut database = LocalDatabase::open(&path)?;
    for table in [
        "live_sessions",
        "rounds",
        "platform_events",
        "answers",
        "round_results",
        "leaderboard_entries",
        "voice_jobs",
        "event_log",
        "snapshots",
        "content_packages",
        "game_packs",
        "questions",
        "cloud_accounts",
        "devices",
        "sync_checkpoints",
    ] {
        assert_eq!(count(&database, table)?, 0, "{table}");
    }
    assert_eq!(database.schema_version()?, crate::LATEST_SCHEMA_VERSION);
    assert_eq!(database.retention_policy()?, RetentionPolicy::new(0, 720)?);
    // The reset database is immediately usable, without rebuilding schema.
    seed_history(&mut database)?;
    assert_eq!(
        database
            .recover_session(&session_id()?)?
            .state
            .results()
            .len(),
        1
    );
    Ok(())
}

#[test]
fn failed_reset_rolls_back_sessions_cache_accounts_and_settings() -> TestResult {
    let mut database = LocalDatabase::in_memory()?;
    seed_history(&mut database)?;
    seed_account(&database)?;
    let policy = RetentionPolicy::new(24, 48)?;
    database.set_retention_policy(policy)?;
    let before = database.recover_session(&session_id()?)?;
    database.connection.execute_batch("CREATE TRIGGER fail_reset BEFORE DELETE ON cloud_accounts BEGIN SELECT RAISE(ABORT,'injected'); END;")?;
    assert!(matches!(
        database.delete_all_local_data(),
        Err(PersistenceError::Sqlite { .. })
    ));
    assert_eq!(database.recover_session(&session_id()?)?, before);
    assert_eq!(database.retention_policy()?, policy);
    assert_eq!(count(&database, "content_packages")?, 1);
    assert_eq!(count(&database, "devices")?, 1);
    database
        .connection
        .execute_batch("DROP TRIGGER fail_reset")?;
    database.delete_all_local_data()?;
    Ok(())
}

#[test]
fn privacy_crash_child() -> TestResult {
    let Some(path) = std::env::var_os("LQS_PRIVACY_CRASH_DATABASE") else {
        return Ok(());
    };
    let mut database = LocalDatabase::open(path)?;
    match std::env::var("LQS_PRIVACY_OPERATION")?.as_str() {
        "batch" => {
            database.purge_expired_sessions(now()?, batch(10)?)?;
        }
        "session" => {
            database.delete_local_session(&session_id()?)?;
        }
        _ => {
            database.delete_all_local_data()?;
        }
    }
    Err("privacy crash injection did not exit".into())
}

#[test]
fn process_exit_before_privacy_commit_preserves_replay_and_allows_retry() -> TestResult {
    for operation in ["batch", "session", "reset"] {
        let directory = tempfile::tempdir()?;
        let path = directory.path().join("privacy-crash.sqlite");
        let before;
        {
            let mut database = LocalDatabase::open(&path)?;
            seed_history(&mut database)?;
            database.set_retention_policy(RetentionPolicy::new(0, 24)?)?;
            before = database.recover_session(&session_id()?)?;
        }
        let output = std::process::Command::new(std::env::current_exe()?)
            .args([
                "--exact",
                "tests::privacy::deletion::privacy_crash_child",
                "--nocapture",
            ])
            .env("LQS_PRIVACY_CRASH_DATABASE", &path)
            .env("LQS_PRIVACY_CRASH", "before_commit")
            .env("LQS_PRIVACY_OPERATION", operation)
            .output()?;
        assert_eq!(output.status.code(), Some(73), "{operation}");
        let mut database = LocalDatabase::open(&path)?;
        assert_eq!(database.recover_session(&session_id()?)?, before);
        assert_eq!(count(&database, "answers")?, 1);
        match operation {
            "batch" => {
                assert_eq!(
                    database
                        .purge_expired_sessions(now()?, batch(10)?)?
                        .deleted_sessions,
                    1
                );
            }
            "session" => {
                assert_eq!(
                    database.delete_local_session(&session_id()?)?,
                    SessionDeletion::Deleted
                );
            }
            _ => {
                assert_eq!(database.delete_all_local_data()?.deleted_sessions, 1);
            }
        }
    }
    Ok(())
}
