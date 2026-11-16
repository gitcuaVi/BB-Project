use super::*;
use rusqlite::params;

#[test]
fn event_identity_is_unique_across_sessions_but_scoped_to_platform() -> TestResult {
    let database = LocalDatabase::in_memory()?;
    seed_session(&database)?;
    let sql = "INSERT INTO platform_events (session_id,platform,event_id,event_type,platform_user_id,clock_epoch_id,received_monotonic_ms) VALUES (?1,?2,'event-1','comment','viewer-1','runtime-1',1000)";
    assert!(
        database
            .connection
            .execute(sql, ["session-1", "simulator"])
            .is_err()
    );
    database.connection.execute(sql, ["session-1", "youtube"])?;
    database.connection.execute_batch("INSERT INTO live_sessions VALUES ('session-2','package-1','active','2026-11-15T00:00:00.000Z',NULL)")?;
    assert!(
        database
            .connection
            .execute(sql, ["session-2", "simulator"])
            .is_err()
    );
    Ok(())
}

#[test]
fn answer_lookup_uses_round_user_index_and_duplicate_event_is_rejected() -> TestResult {
    let database = LocalDatabase::in_memory()?;
    seed_session(&database)?;
    let sql = "INSERT INTO answers (session_id,round_id,platform,event_id,platform_user_id,is_correct,reason_code,response_time_ms,score) VALUES ('session-1','round-1','simulator','event-1','viewer-1',1,'correct',100,1000)";
    database.connection.execute_batch(sql)?;
    assert!(database.connection.execute_batch(sql).is_err());
    let plan: String = database.connection.query_row("EXPLAIN QUERY PLAN SELECT * FROM answers WHERE round_id='round-1' AND platform_user_id='viewer-1'", [], |row| row.get(3))?;
    assert!(plan.contains("answers_round_user"), "{plan}");
    Ok(())
}

#[test]
fn foreign_keys_reject_cross_session_answers_and_questions_from_unpinned_package() -> TestResult {
    let database = LocalDatabase::in_memory()?;
    seed_session(&database)?;
    database.connection.execute_batch("INSERT INTO live_sessions VALUES ('session-2','package-1','active','2026-11-15T00:00:00.000Z',NULL);
        INSERT INTO rounds (round_id,session_id,package_id,question_id,round_number,round_state,clock_epoch_id) VALUES ('round-2','session-2','package-1','question-1',1,'preparing','runtime-1');")?;
    assert!(database.connection.execute_batch("INSERT INTO answers (session_id,round_id,platform,event_id,platform_user_id,is_correct,reason_code,score) VALUES ('session-2','round-2','simulator','event-1','viewer-1',0,'incorrect',0)").is_err());
    assert!(database.connection.execute_batch("INSERT INTO rounds (round_id,session_id,package_id,question_id,round_number,round_state,clock_epoch_id) VALUES ('invalid','session-1','another-package','question-1',2,'preparing','runtime-1')").is_err());
    assert!(
        database
            .connection
            .execute(
                "DELETE FROM content_packages WHERE package_id='package-1'",
                []
            )
            .is_err()
    );
    Ok(())
}

#[test]
fn constraints_reject_invalid_state_scores_json_and_partial_time_window() -> TestResult {
    let database = LocalDatabase::in_memory()?;
    seed_session(&database)?;
    for sql in [
        "UPDATE rounds SET round_state='unknown'",
        "UPDATE rounds SET accept_from_monotonic_ms=1000",
        "UPDATE rounds SET accept_from_monotonic_ms=1000,accept_until_monotonic_ms=999",
        "UPDATE questions SET question_json='not-json'",
        "UPDATE questions SET question_json='[]'",
        "UPDATE content_packages SET manifest_sha256='bad'",
        "UPDATE app_settings SET raw_comment_retention_hours=-1",
        "UPDATE app_settings SET audio_volume_percent=101",
        "INSERT INTO leaderboard_entries VALUES ('session-1','simulator','viewer-1',-1,0,0)",
    ] {
        assert!(
            database.connection.execute_batch(sql).is_err(),
            "accepted {sql}"
        );
    }
    let retention: u32 = database.connection.query_row(
        "SELECT raw_comment_retention_hours FROM app_settings",
        [],
        |row| row.get(0),
    )?;
    assert_eq!(retention, 0);
    Ok(())
}

#[test]
fn schema_accepts_every_contract_platform_event_type_and_voice_status() -> TestResult {
    let database = LocalDatabase::in_memory()?;
    seed_session(&database)?;
    let event_schema: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../contracts/json-schema/platform-event.v1.schema.json"
    ))?;
    let event_types = event_schema["properties"]["event_type"]["enum"]
        .as_array()
        .ok_or("missing event types")?;
    for event_type in event_types {
        let event_type = event_type.as_str().ok_or("event type must be string")?;
        database.connection.execute("INSERT INTO platform_events (session_id,platform,event_id,event_type,clock_epoch_id,received_monotonic_ms) VALUES ('session-1','simulator',?1,?1,'runtime-1',1000)", [event_type])?;
    }
    let view_schema: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../contracts/json-schema/shared/game-view.v1.schema.json"
    ))?;
    let statuses = view_schema["$defs"]["voice_job"]["properties"]["status"]["enum"]
        .as_array()
        .ok_or("missing voice status")?;
    for status in statuses {
        let status = status.as_str().ok_or("voice status must be string")?;
        database.connection.execute("INSERT INTO voice_jobs (voice_job_id,session_id,round_id,status) VALUES (?1,'session-1','round-1',?1)", [status])?;
    }
    Ok(())
}

#[test]
fn session_deletion_removes_owned_records_and_keeps_cached_content() -> TestResult {
    let database = LocalDatabase::in_memory()?;
    seed_session(&database)?;
    database.connection.execute_batch("INSERT INTO answers (session_id,round_id,platform,event_id,platform_user_id,is_correct,reason_code,score) VALUES ('session-1','round-1','simulator','event-1','viewer-1',0,'incorrect',0);
        INSERT INTO round_results VALUES ('round-1','session-1','{}');
        INSERT INTO leaderboard_entries VALUES ('session-1','simulator','viewer-1',0,0,0);
        INSERT INTO voice_jobs (voice_job_id,session_id,round_id,status) VALUES ('voice-1','session-1','round-1','queued');
        INSERT INTO event_log VALUES ('session-1',1,'engine-event-1','round_prepared',1,'2026-11-15T00:00:00.000Z','{}');")?;
    database.connection.execute(
        "INSERT INTO snapshots VALUES ('session-1',1,1,'runtime-1',1,'{}',?1)",
        params!["a".repeat(64)],
    )?;
    database
        .connection
        .execute("DELETE FROM live_sessions", [])?;
    for table in [
        "rounds",
        "answers",
        "platform_events",
        "round_results",
        "leaderboard_entries",
        "voice_jobs",
        "event_log",
        "snapshots",
    ] {
        let count: u32 =
            database
                .connection
                .query_row(&format!("SELECT count(*) FROM {table}"), [], |row| {
                    row.get(0)
                })?;
        assert_eq!(count, 0, "{table}");
    }
    assert_eq!(
        database
            .connection
            .query_row("SELECT count(*) FROM content_packages", [], |row| row
                .get::<_, u32>(0))?,
        1
    );
    Ok(())
}

#[test]
fn file_connections_enable_foreign_keys_wal_and_full_durability_after_reopen() -> TestResult {
    // ADR 0005: reject dependency downgrades into the SQLite WAL-reset bug range.
    assert!(rusqlite::version_number() >= 3_051_003);
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("durable.sqlite3");
    for _ in 0..2 {
        let database = LocalDatabase::open(&path)?;
        for (pragma, expected) in [
            ("foreign_keys", 1),
            ("synchronous", 2),
            ("busy_timeout", 5000),
            ("secure_delete", 1),
        ] {
            let actual: i64 = database
                .connection
                .pragma_query_value(None, pragma, |row| row.get(0))?;
            assert_eq!(actual, expected, "{pragma}");
        }
        let journal: String =
            database
                .connection
                .pragma_query_value(None, "journal_mode", |row| row.get(0))?;
        assert_eq!(journal, "wal");
        let check: String = database
            .connection
            .pragma_query_value(None, "quick_check", |row| row.get(0))?;
        assert_eq!(check, "ok");
        let violations = database
            .connection
            .prepare("PRAGMA foreign_key_check")?
            .query_map([], |_| Ok(()))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        assert!(violations.is_empty());
    }
    Ok(())
}
