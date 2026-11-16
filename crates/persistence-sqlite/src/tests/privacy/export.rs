use super::*;

#[test]
fn export_contains_history_and_pinned_metadata_but_excludes_unselected_columns() -> TestResult {
    let mut database = LocalDatabase::in_memory()?;
    seed_history(&mut database)?;
    database.connection.execute_batch(
        "INSERT INTO cloud_accounts VALUES ('account-marker','vault://test-reference');
         INSERT INTO devices VALUES ('device-marker','account-marker','vault://test-device-reference');
         INSERT INTO sync_checkpoints VALUES ('device-marker','content','cursor-marker');
         UPDATE content_packages SET manifest_json='{\"unselected_marker\":\"manifest-marker\"}';
         UPDATE questions SET question_json='{\"unselected_marker\":\"question-marker\"}';",
    )?;
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("history.json");
    let result = database.export_local_data(&path)?;
    assert_eq!(result.exported_sessions, 1);
    let contents = std::fs::read_to_string(path)?;
    let value: serde_json::Value = serde_json::from_str(&contents)?;
    let expected: serde_json::Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/history-export.v1.json"
    ))?;
    assert_eq!(value, expected);
    assert_eq!(value["format_version"], 1);
    assert_eq!(value["sessions"][0]["package_id"], "package-1");
    assert_eq!(value["sessions"][0]["game_pack_version"], "1.0.0");
    let exported: live_quiz_domain::recovery::SettledSession =
        serde_json::from_value(value["sessions"][0]["settled"].clone())?;
    assert_eq!(exported, database.recover_session(&session_id()?)?.state);
    for marker in [
        "vault://",
        "credential_vault_ref",
        "account-marker",
        "device-marker",
        "cursor-marker",
        "manifest-marker",
        "question-marker",
        "raw_comment\"",
    ] {
        assert!(
            !contents.contains(marker),
            "exported unselected field {marker}"
        );
    }
    Ok(())
}

#[test]
fn export_never_overwrites_existing_files_and_failed_export_leaves_no_partial_target() -> TestResult
{
    let directory = tempfile::tempdir()?;
    let existing = directory.path().join("existing.json");
    std::fs::write(&existing, b"preserve me")?;
    let mut database = LocalDatabase::in_memory()?;
    seed_history(&mut database)?;
    assert!(matches!(
        database.export_local_data(&existing),
        Err(PersistenceError::Io { .. })
    ));
    assert_eq!(std::fs::read(&existing)?, b"preserve me");
    let invalid = directory.path().join("missing").join("history.json");
    assert!(matches!(
        database.export_local_data(&invalid),
        Err(PersistenceError::Io { .. })
    ));
    let target = directory.path().join("failed.json");
    database
        .connection
        .execute("UPDATE event_log SET schema_version=2", [])?;
    assert!(database.export_local_data(&target).is_err());
    assert!(!target.exists());
    assert_eq!(std::fs::read_dir(directory.path())?.count(), 1);
    Ok(())
}

#[test]
fn export_is_deterministic_and_empty_database_exports_valid_json() -> TestResult {
    let directory = tempfile::tempdir()?;
    let mut database = LocalDatabase::in_memory()?;
    let empty = directory.path().join("empty.json");
    assert_eq!(database.export_local_data(&empty)?.exported_sessions, 0);
    let value: serde_json::Value = serde_json::from_slice(&std::fs::read(empty)?)?;
    assert_eq!(value["sessions"], serde_json::json!([]));
    seed_history(&mut database)?;
    let first = directory.path().join("first.json");
    let second = directory.path().join("second.json");
    database.export_local_data(&first)?;
    database.export_local_data(&second)?;
    assert_eq!(std::fs::read(first)?, std::fs::read(second)?);
    Ok(())
}

#[test]
fn export_reports_snapshot_fallback_and_never_silently_skips_corrupt_sessions() -> TestResult {
    let mut database = LocalDatabase::in_memory()?;
    seed_history(&mut database)?;
    database
        .connection
        .execute("UPDATE snapshots SET checksum_sha256=?1", ["b".repeat(64)])?;
    let directory = tempfile::tempdir()?;
    assert_eq!(
        database
            .export_local_data(directory.path().join("fallback.json"))?
            .rejected_snapshots,
        1
    );
    add_session(&database, "another", "active", None)?;
    database
        .connection
        .execute("UPDATE event_log SET payload_json='{}'", [])?;
    let failed = directory.path().join("failed.json");
    assert!(database.export_local_data(&failed).is_err());
    assert!(!failed.exists());
    Ok(())
}
