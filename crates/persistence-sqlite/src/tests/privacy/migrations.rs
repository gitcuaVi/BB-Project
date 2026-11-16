use super::*;

#[test]
fn retention_migration_up_down_preserves_legacy_rows_and_settings() -> TestResult {
    let mut database = LocalDatabase::in_memory()?;
    database.migrate_to(2)?;
    seed_session(&database)?;
    database.connection.execute(
        "UPDATE app_settings SET locale='en-US',raw_comment_retention_hours=12",
        [],
    )?;
    database.migrate_to(3)?;
    assert_eq!(database.retention_policy()?, RetentionPolicy::new(12, 720)?);
    database.set_retention_policy(RetentionPolicy::new(24, 48)?)?;
    database.migrate_to(2)?;
    assert_eq!(count(&database, "live_sessions")?, 1);
    database.migrate_to(3)?;
    assert_eq!(database.retention_policy()?, RetentionPolicy::new(24, 720)?);
    let locale: String =
        database
            .connection
            .query_row("SELECT locale FROM app_settings", [], |row| row.get(0))?;
    assert_eq!(locale, "en-US");
    for value in [-1, 87601] {
        assert!(
            database
                .connection
                .execute(
                    "UPDATE app_settings SET completed_session_retention_hours=?1",
                    [value]
                )
                .is_err()
        );
    }
    Ok(())
}

#[test]
fn failed_retention_migration_rolls_back_added_column_and_journal() -> TestResult {
    let mut database = LocalDatabase::in_memory()?;
    database.migrate_to(2)?;
    seed_session(&database)?;
    database
        .connection
        .execute_batch("CREATE INDEX live_sessions_retention ON live_sessions(session_id)")?;
    assert!(matches!(
        database.migrate_to(3),
        Err(PersistenceError::Sqlite { .. })
    ));
    assert_eq!(database.schema_version()?, 2);
    assert!(
        database
            .connection
            .prepare("SELECT completed_session_retention_hours FROM app_settings")
            .is_err()
    );
    database
        .connection
        .execute_batch("DROP INDEX live_sessions_retention")?;
    database.migrate_to(3)?;
    assert_eq!(database.retention_policy()?, RetentionPolicy::new(0, 720)?);
    assert_eq!(count(&database, "live_sessions")?, 1);
    Ok(())
}
