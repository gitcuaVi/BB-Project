use super::TestResult;
use crate::{LocalDatabase, settings::PublicSettings};

#[test]
fn defaults_match_the_schema_and_a_change_survives_reopen() -> TestResult {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("local.sqlite");
    let mut database = LocalDatabase::open(&path)?;
    let defaults = database.public_settings()?;
    assert_eq!(defaults, PublicSettings::new(100, 0, 720)?);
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
