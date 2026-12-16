use super::{TestResult, seed_session};
use crate::{LocalDatabase, settings::PublicSettings};

#[test]
fn defaults_match_the_schema_and_a_change_survives_reopen() -> TestResult {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("local.sqlite");
    let mut database = LocalDatabase::open(&path)?;
    let defaults = database.public_settings()?;
    assert_eq!(defaults, PublicSettings::new(100, 0, 720)?);
    assert_eq!(defaults, PublicSettings::defaults());
    let changed = PublicSettings::new(35, 0, 168)?;
    database.save_public_settings(changed)?;
    database.save_public_settings(changed)?;
    drop(database);
    assert_eq!(LocalDatabase::open(&path)?.public_settings()?, changed);
    Ok(())
}

#[test]
fn rejects_out_of_range_values_before_storage() {
    assert!(PublicSettings::new(101, 0, 720).is_err());
    assert!(PublicSettings::new(100, 8761, 720).is_err());
    assert!(PublicSettings::new(100, 0, 87_601).is_err());
}

#[test]
fn deserialization_validates_and_refuses_unknown_fields() -> TestResult {
    let valid = r#"{"audio_volume_percent":40,"raw_comment_retention_hours":0,
        "completed_session_retention_hours":24}"#;
    assert_eq!(
        serde_json::from_str::<PublicSettings>(valid)?,
        PublicSettings::new(40, 0, 24)?
    );
    let too_loud = valid.replace("40", "140");
    assert!(serde_json::from_str::<PublicSettings>(&too_loud).is_err());
    let smuggled = valid.replace('}', r#","openai_api_key":"sk-secret"}"#);
    assert!(serde_json::from_str::<PublicSettings>(&smuggled).is_err());
    Ok(())
}

#[test]
fn serializes_flat_and_reads_its_own_output_back() -> TestResult {
    let settings = PublicSettings::new(55, 12, 96)?;
    let json = serde_json::to_value(settings)?;
    assert_eq!(
        json,
        serde_json::json!({
            "audio_volume_percent": 55,
            "raw_comment_retention_hours": 12,
            "completed_session_retention_hours": 96
        })
    );
    assert_eq!(serde_json::from_value::<PublicSettings>(json)?, settings);
    Ok(())
}

#[test]
fn reset_restores_defaults_without_touching_the_pack_selection() -> TestResult {
    let mut database = LocalDatabase::in_memory()?;
    seed_session(&database)?;
    database.connection.execute_batch(
        "UPDATE app_settings SET selected_package_id=(SELECT min(package_id) FROM content_packages)",
    )?;
    let selection = |database: &LocalDatabase| -> rusqlite::Result<Option<String>> {
        database
            .connection
            .query_row("SELECT selected_package_id FROM app_settings", [], |row| {
                row.get(0)
            })
    };
    let before = selection(&database)?;
    assert!(before.is_some());
    database.save_public_settings(PublicSettings::new(10, 5, 1)?)?;
    assert_eq!(
        database.reset_public_settings()?,
        PublicSettings::defaults()
    );
    assert_eq!(selection(&database)?, before);
    Ok(())
}

#[test]
fn a_failed_save_keeps_the_stored_values() -> TestResult {
    let mut database = LocalDatabase::in_memory()?;
    let stored = PublicSettings::new(60, 0, 48)?;
    database.save_public_settings(stored)?;
    database
        .connection
        .execute_batch("DELETE FROM app_settings")?;
    assert!(database.save_public_settings(stored).is_err());
    Ok(())
}
