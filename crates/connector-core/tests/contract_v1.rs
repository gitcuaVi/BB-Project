//! `PlatformEvent` đọc/ghi đúng mọi fixture valid của contract v1 và từ chối mọi fixture invalid,
//! cùng kết quả với validator TypeScript và PHP.

use live_quiz_connector_core::PlatformEvent;
use serde::Deserialize;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[derive(Deserialize)]
struct Fixture {
    description: String,
    expected_valid: bool,
    message: Value,
}

fn fixtures(folder: &str) -> Result<Vec<(String, Fixture)>, Box<dyn std::error::Error>> {
    let dir: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../contracts/fixtures/platform-event")
        .join(folder);
    let mut loaded = Vec::new();
    for entry in fs::read_dir(&dir)? {
        let path = entry?.path();
        if path
            .extension()
            .is_some_and(|extension| extension == "json")
        {
            let name = path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            loaded.push((name, serde_json::from_str(&fs::read_to_string(&path)?)?));
        }
    }
    assert!(!loaded.is_empty(), "no fixtures in {}", dir.display());
    Ok(loaded)
}

#[test]
fn reads_and_writes_every_valid_platform_event_fixture() -> TestResult {
    for (name, fixture) in fixtures("valid")? {
        assert!(fixture.expected_valid);
        let event = PlatformEvent::from_json(fixture.message.clone())
            .map_err(|error| format!("{name}: {error}"))?;
        assert_eq!(
            serde_json::to_value(&event)?,
            fixture.message,
            "{name} must serialize back unchanged"
        );
    }
    Ok(())
}

#[test]
fn rejects_every_invalid_platform_event_fixture() -> TestResult {
    for (name, fixture) in fixtures("invalid")? {
        assert!(!fixture.expected_valid);
        assert!(
            PlatformEvent::from_json(fixture.message.clone()).is_err(),
            "{name} ({}) must be rejected",
            fixture.description
        );
        assert!(
            serde_json::from_value::<PlatformEvent>(fixture.message).is_err(),
            "{name} via serde"
        );
    }
    Ok(())
}
