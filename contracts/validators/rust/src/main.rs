//! Module 00: validate cùng schema/fixture với TypeScript và PHP, không tải $ref bên ngoài.

use jsonschema::{Draft, Registry, Validator};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

#[derive(Debug)]
enum CheckError {
    Read {
        path: PathBuf,
        source: std::io::Error,
    },
    Json {
        path: PathBuf,
        source: serde_json::Error,
    },
    Layout {
        path: PathBuf,
        reason: &'static str,
    },
    Schema {
        path: PathBuf,
        source: Box<dyn Error + Send + Sync>,
    },
    Mismatch {
        path: PathBuf,
        expected: bool,
        actual: bool,
    },
}

impl fmt::Display for CheckError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Read { path, source } => {
                write!(formatter, "Cannot read {}: {source}", path.display())
            }
            Self::Json { path, source } => {
                write!(formatter, "Cannot parse {}: {source}", path.display())
            }
            Self::Layout { path, reason } => write!(formatter, "{}: {reason}", path.display()),
            Self::Schema { path, source } => {
                write!(formatter, "Cannot compile {}: {source}", path.display())
            }
            Self::Mismatch {
                path,
                expected,
                actual,
            } => write!(
                formatter,
                "{}: expected_valid={expected}, Rust says {actual}",
                path.display()
            ),
        }
    }
}

impl Error for CheckError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Read { source, .. } => Some(source),
            Self::Json { source, .. } => Some(source),
            Self::Schema { source, .. } => Some(source.as_ref()),
            Self::Layout { .. } | Self::Mismatch { .. } => None,
        }
    }
}

fn layout(path: &Path, reason: &'static str) -> CheckError {
    CheckError::Layout {
        path: path.to_owned(),
        reason,
    }
}

fn json_files(directory: &Path) -> Result<Vec<PathBuf>, CheckError> {
    let entries = fs::read_dir(directory).map_err(|source| CheckError::Read {
        path: directory.to_owned(),
        source,
    })?;
    let mut paths = Vec::new();
    for entry in entries {
        let path = entry
            .map_err(|source| CheckError::Read {
                path: directory.to_owned(),
                source,
            })?
            .path();
        if path
            .extension()
            .is_some_and(|extension| extension == "json")
        {
            paths.push(path);
        }
    }
    paths.sort();
    if paths.is_empty() {
        return Err(layout(directory, "no JSON files"));
    }
    Ok(paths)
}

fn read_json(path: &Path) -> Result<Value, CheckError> {
    let bytes = fs::read(path).map_err(|source| CheckError::Read {
        path: path.to_owned(),
        source,
    })?;
    serde_json::from_slice(&bytes).map_err(|source| CheckError::Json {
        path: path.to_owned(),
        source,
    })
}

fn schema_name(path: &Path) -> Result<String, CheckError> {
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .and_then(|name| name.strip_suffix(".schema.json"))
        .and_then(|name| name.rsplit_once(".v"))
        .filter(|(name, major)| {
            !name.is_empty()
                && !major.is_empty()
                && name
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
                && major.bytes().all(|byte| byte.is_ascii_digit())
        })
        .map(|(name, _)| name.to_owned());
    name.ok_or_else(|| layout(path, "expected <name>.v<major>.schema.json"))
}

fn compile_schemas(root: &Path) -> Result<BTreeMap<String, Validator>, CheckError> {
    let schema_directory = root.join("json-schema");
    let top_level = json_files(&schema_directory)?;
    let paths = json_files(&schema_directory.join("shared"))?
        .into_iter()
        .chain(top_level.iter().cloned());
    let mut registry = Registry::new();
    let mut ids = BTreeSet::new();
    let mut schemas = Vec::new();
    for path in paths {
        let name = schema_name(&path)?;
        let document = read_json(&path)?;
        let id = document
            .get("$id")
            .and_then(Value::as_str)
            .filter(|id| !id.is_empty())
            .ok_or_else(|| layout(&path, "schema must be an object with a nonempty $id"))?;
        if !ids.insert(id.to_owned()) {
            return Err(layout(&path, "duplicate schema $id"));
        }
        registry = registry
            .add(id, document.clone())
            .map_err(|source| CheckError::Schema {
                path: path.clone(),
                source: Box::new(source),
            })?;
        schemas.push((path, name, document));
    }
    let registry = registry.prepare().map_err(|source| CheckError::Schema {
        path: schema_directory,
        source: Box::new(source),
    })?;
    let mut validators = BTreeMap::new();
    for (path, name, document) in schemas {
        let validator = jsonschema::options()
            .with_draft(Draft::Draft202012)
            .should_validate_formats(true)
            .with_registry(&registry)
            .build(&document)
            .map_err(|source| CheckError::Schema {
                path: path.clone(),
                source: Box::new(source),
            })?;
        if top_level.contains(&path) && validators.insert(name, validator).is_some() {
            return Err(layout(
                &path,
                "multiple major versions need separate fixture directories",
            ));
        }
    }
    Ok(validators)
}

fn check_fixture(
    path: &Path,
    folder_is_valid: bool,
    validator: &Validator,
) -> Result<(), CheckError> {
    let fixture = read_json(path)?;
    validate_fixture(path, &fixture, folder_is_valid, validator)
}

fn validate_fixture(
    path: &Path,
    fixture: &Value,
    folder_is_valid: bool,
    validator: &Validator,
) -> Result<(), CheckError> {
    let expected = fixture
        .get("expected_valid")
        .and_then(Value::as_bool)
        .ok_or_else(|| layout(path, "expected_valid must be boolean"))?;
    if expected != folder_is_valid {
        return Err(layout(path, "expected_valid does not match fixture folder"));
    }
    let message = fixture
        .get("message")
        .ok_or_else(|| layout(path, "missing message"))?;
    let actual = validator.is_valid(message);
    if actual != expected {
        return Err(CheckError::Mismatch {
            path: path.to_owned(),
            expected,
            actual,
        });
    }
    Ok(())
}

#[derive(Debug)]
struct CheckReport {
    schema_count: usize,
    fixture_count: usize,
}

fn check_contracts(root: &Path) -> Result<CheckReport, CheckError> {
    let validators = compile_schemas(root)?;
    let mut fixture_count = 0;
    for (name, validator) in &validators {
        for (folder, expected) in [("valid", true), ("invalid", false)] {
            for path in json_files(&root.join("fixtures").join(name).join(folder))? {
                check_fixture(&path, expected, validator)?;
                fixture_count += 1;
            }
        }
    }
    Ok(CheckReport {
        schema_count: validators.len(),
        fixture_count,
    })
}

fn contracts_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn main() -> ExitCode {
    match check_contracts(&contracts_root()) {
        Ok(report) => {
            println!(
                "Rust validator: {} fixtures across {} schemas agree with expected_valid.",
                report.fixture_count, report.schema_count
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("Rust validator failed: {error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    type TestResult = Result<(), Box<dyn Error>>;

    #[test]
    fn every_shared_fixture_agrees_with_rust() -> TestResult {
        let report = check_contracts(&contracts_root())?;
        assert!(report.schema_count > 0);
        assert!(report.fixture_count >= report.schema_count * 2);
        Ok(())
    }

    #[test]
    fn validates_formats_and_cross_schema_references() -> TestResult {
        let validators = compile_schemas(&contracts_root())?;
        let response = &validators["account-entitlements-response"];
        let path = contracts_root().join("fixtures/account-entitlements-response/valid");
        let fixture = read_json(&json_files(&path)?[0])?;
        let mut message = fixture["message"].clone();
        assert!(response.is_valid(&message));
        message["plan_expires_at"] = json!("not-a-date");
        assert!(!response.is_valid(&message));
        message = fixture["message"].clone();
        message["capabilities"]["max_platforms"] = json!(0);
        assert!(!response.is_valid(&message));
        Ok(())
    }

    #[test]
    fn rejects_unknown_external_references_without_retrieval() {
        for reference in [
            "https://unavailable.invalid/schema.json",
            "file:///unavailable/schema.json",
        ] {
            let schema = json!({"$ref": reference});
            assert!(jsonschema::options().build(&schema).is_err());
        }
    }

    #[test]
    fn refuses_inconsistent_metadata_missing_messages_and_disagreements() -> TestResult {
        let validator = jsonschema::validator_for(&json!({"type": "null"}))?;
        let path = Path::new("fixture.json");
        for fixture in [
            json!({"expected_valid": "true", "message": null}),
            json!({"expected_valid": false, "message": null}),
            json!({"expected_valid": true}),
        ] {
            assert!(matches!(
                validate_fixture(path, &fixture, true, &validator),
                Err(CheckError::Layout { .. })
            ));
        }
        let fixture = json!({"expected_valid": true, "message": "invalid"});
        assert!(matches!(
            validate_fixture(path, &fixture, true, &validator),
            Err(CheckError::Mismatch {
                expected: true,
                actual: false,
                ..
            })
        ));
        Ok(())
    }

    #[test]
    fn rejects_schema_names_outside_the_versioned_convention() {
        assert!(schema_name(Path::new("platform-event.schema.json")).is_err());
        assert!(schema_name(Path::new("platform-event.vx.schema.json")).is_err());
        assert!(schema_name(Path::new("PlatformEvent.v1.schema.json")).is_err());
        assert_eq!(
            schema_name(Path::new("platform-event.v1.schema.json"))
                .ok()
                .as_deref(),
            Some("platform-event")
        );
    }
}
