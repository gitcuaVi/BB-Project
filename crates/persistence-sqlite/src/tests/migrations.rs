use super::*;
use crate::{LATEST_SCHEMA_VERSION, PersistenceError, migrations};

#[test]
fn creates_every_required_table_and_repeated_migration_preserves_rows() -> TestResult {
    let mut database = LocalDatabase::in_memory()?;
    for table in [
        "app_settings",
        "cloud_accounts",
        "devices",
        "content_packages",
        "game_packs",
        "questions",
        "package_assets",
        "live_sessions",
        "rounds",
        "platform_events",
        "answers",
        "round_results",
        "leaderboard_entries",
        "voice_jobs",
        "event_log",
        "snapshots",
        "sync_checkpoints",
        "catalog_cursors",
        "catalog_versions",
    ] {
        assert!(
            table_exists(&database.connection, table)?,
            "missing {table}"
        );
    }
    seed_session(&database)?;
    database.migrate_to(LATEST_SCHEMA_VERSION)?;
    assert_eq!(database.schema_version()?, LATEST_SCHEMA_VERSION);
    assert_eq!(
        database
            .connection
            .query_row("SELECT count(*) FROM live_sessions", [], |row| row
                .get::<_, u32>(0))?,
        1
    );
    Ok(())
}

#[test]
fn upgrade_of_frozen_v1_fixture_preserves_pinned_session_on_reopen() -> TestResult {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("legacy.sqlite3");
    let connection = Connection::open(&path)?;
    connection.execute_batch(include_str!("../../tests/fixtures/schema-v1.sql"))?;
    drop(connection);
    let database = LocalDatabase::open(&path)?;
    assert_eq!(database.schema_version()?, LATEST_SCHEMA_VERSION);
    assert!(table_exists(&database.connection, "snapshots")?);
    assert_eq!(
        database.connection.query_row(
            "SELECT package_id FROM live_sessions WHERE session_id='session-1'",
            [],
            |row| row.get::<_, String>(0)
        )?,
        "package-1"
    );
    assert_eq!(
        database.connection.query_row(
            "SELECT question_id FROM rounds WHERE round_id='round-1'",
            [],
            |row| row.get::<_, String>(0)
        )?,
        "question-1"
    );
    assert_eq!(
        database
            .connection
            .query_row("SELECT count(*) FROM platform_events", [], |row| row
                .get::<_, u32>(0))?,
        1
    );
    drop(database);
    assert_eq!(
        LocalDatabase::open(&path)?.schema_version()?,
        LATEST_SCHEMA_VERSION
    );
    Ok(())
}

#[test]
fn downgrade_and_reapply_preserves_older_tables_then_returns_to_empty_schema() -> TestResult {
    let mut database = LocalDatabase::in_memory()?;
    seed_session(&database)?;
    database.migrate_to(1)?;
    assert!(!table_exists(&database.connection, "event_log")?);
    assert!(!table_exists(&database.connection, "snapshots")?);
    assert!(!table_exists(&database.connection, "sync_checkpoints")?);
    assert_eq!(database.schema_version()?, 1);
    database.migrate_to(2)?;
    assert_eq!(
        database
            .connection
            .query_row("SELECT count(*) FROM rounds", [], |row| row
                .get::<_, u32>(0))?,
        1
    );
    database.migrate_to(0)?;
    assert_eq!(database.schema_version()?, 0);
    let count: u32 = database.connection.query_row("SELECT count(*) FROM sqlite_schema WHERE name NOT LIKE 'sqlite_%' AND name <> 'schema_migrations'", [], |row| row.get(0))?;
    assert_eq!(count, 0);
    database.migrate_to(2)?;
    assert_eq!(database.schema_version()?, 2);
    Ok(())
}

#[test]
fn failed_upgrade_rolls_back_schema_and_journal_and_can_retry_after_reopen() -> TestResult {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("interrupted.sqlite3");
    let mut database = LocalDatabase::open(&path)?;
    database.migrate_to(1)?;
    seed_session(&database)?;
    database
        .connection
        .execute_batch("CREATE TABLE snapshots (collision TEXT);")?;
    // Migration 2 creates event_log before failing on the existing snapshots table.
    assert!(matches!(
        database.migrate_to(2),
        Err(PersistenceError::Sqlite {
            operation: "apply schema migration",
            ..
        })
    ));
    assert_eq!(database.schema_version()?, 1);
    assert!(!table_exists(&database.connection, "event_log")?);
    drop(database);
    let connection = Connection::open(&path)?;
    assert_eq!(migrations::current_version(&connection)?, 1);
    assert!(!table_exists(&connection, "event_log")?);
    connection.execute_batch("DROP TABLE snapshots;")?;
    drop(connection);
    let database = LocalDatabase::open(&path)?;
    assert_eq!(database.schema_version()?, LATEST_SCHEMA_VERSION);
    assert_eq!(
        database
            .connection
            .query_row("SELECT count(*) FROM rounds", [], |row| row
                .get::<_, u32>(0))?,
        1
    );
    Ok(())
}

#[test]
fn refuses_newer_schema_history_gaps_and_modified_migration_sources() -> TestResult {
    for sql in [
        "UPDATE schema_migrations SET up_sql='modified' WHERE version=1",
        "UPDATE schema_migrations SET down_sql='modified' WHERE version=2",
        "UPDATE schema_migrations SET name='renamed' WHERE version=1",
        "DELETE FROM schema_migrations WHERE version=1",
    ] {
        let mut database = LocalDatabase::in_memory()?;
        database.connection.execute_batch(sql)?;
        assert!(matches!(
            database.migrate_to(2),
            Err(PersistenceError::InvalidMigrationHistory { .. })
        ));
    }
    let mut database = LocalDatabase::in_memory()?;
    let future = LATEST_SCHEMA_VERSION + 1;
    database.connection.execute(
        "INSERT INTO schema_migrations VALUES (?1,'future','','')",
        [future],
    )?;
    assert!(matches!(
        database.migrate_to(2),
        Err(PersistenceError::NewerSchema { version, .. }) if version == future
    ));
    assert!(matches!(
        database.migrate_to(future),
        Err(PersistenceError::UnsupportedTarget { target, .. }) if target == future
    ));
    Ok(())
}

#[test]
fn refuses_unmanaged_database_without_dropping_existing_content() -> TestResult {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("unmanaged.sqlite3");
    let connection = Connection::open(&path)?;
    connection.execute_batch(
        "CREATE TABLE unrelated (preserved INTEGER); INSERT INTO unrelated VALUES (42);",
    )?;
    drop(connection);
    assert!(matches!(
        LocalDatabase::open(&path),
        Err(PersistenceError::UnmanagedDatabase)
    ));
    let connection = Connection::open(&path)?;
    assert_eq!(
        connection.query_row("SELECT preserved FROM unrelated", [], |row| row
            .get::<_, u32>(0))?,
        42
    );
    assert!(!table_exists(&connection, "schema_migrations")?);
    Ok(())
}

#[test]
fn refuses_unmanaged_schema_even_with_empty_journal_or_sqlite_like_name() -> TestResult {
    for empty_journal in [false, true] {
        let mut connection = Connection::open_in_memory()?;
        connection.execute_batch("CREATE TABLE sqlitex_user_content (preserved INTEGER)")?;
        if empty_journal {
            connection.execute_batch("CREATE TABLE schema_migrations (version INTEGER PRIMARY KEY, name TEXT, up_sql TEXT, down_sql TEXT)")?;
        }
        assert!(matches!(
            migrations::migrate_to(&mut connection, 2),
            Err(PersistenceError::UnmanagedDatabase)
        ));
        assert!(table_exists(&connection, "sqlitex_user_content")?);
        assert!(!table_exists(&connection, "app_settings")?);
    }
    Ok(())
}
