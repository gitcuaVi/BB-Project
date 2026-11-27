use super::*;
use base64::engine::general_purpose::STANDARD;
use serde::Deserialize;
use std::{error::Error, path::Path, path::PathBuf};

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

fn fixtures_dir(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../contracts/fixtures")
        .join(relative)
}

#[derive(Deserialize)]
struct ScenarioFile {
    path: String,
    content_base64: String,
}

#[derive(Deserialize)]
struct Scenario {
    studio_version: String,
    trusted_public_keys: BTreeMap<String, String>,
    published_change: serde_json::Value,
    manifest_text: String,
    files: Vec<ScenarioFile>,
    expected_decision: String,
    #[serde(default)]
    expected_reason: Option<String>,
}

struct Prepared {
    published: PublishedPackage,
    keys: TrustedSigningKeys,
    studio_version: StudioVersion,
    manifest: Vec<u8>,
    files: BTreeMap<String, Vec<u8>>,
}

impl Prepared {
    fn verify(&self) -> Result<VerifiedPackage, RejectReason> {
        verify_package(
            &self.manifest,
            &self.files,
            VerificationContext {
                published: &self.published,
                trusted_keys: &self.keys,
                studio_version: self.studio_version,
            },
        )
    }
}

fn text(value: &serde_json::Value, field: &str) -> TestResult<String> {
    Ok(value[field]
        .as_str()
        .ok_or(format!("missing {field}"))?
        .to_owned())
}

fn prepare(scenario: &Scenario) -> TestResult<Prepared> {
    let change = &scenario.published_change;
    let published = PublishedPackage {
        package_id: text(change, "package_id")?,
        game_pack_id: text(change, "game_pack_id")?,
        game_pack_version: text(change, "game_pack_version")?,
        manifest_sha256: text(change, "manifest_sha256")?,
        manifest_size_bytes: change["manifest_size_bytes"]
            .as_u64()
            .ok_or("manifest_size_bytes")?,
        minimum_studio_version: text(change, "minimum_studio_version")?,
    };
    let mut keys = TrustedSigningKeys::default();
    for (key_id, key) in &scenario.trusted_public_keys {
        keys.insert_base64url(key_id, key)
            .map_err(|_| format!("bad key {key_id}"))?;
    }
    let mut files = BTreeMap::new();
    for file in &scenario.files {
        files.insert(file.path.clone(), STANDARD.decode(&file.content_base64)?);
    }
    Ok(Prepared {
        published,
        keys,
        studio_version: StudioVersion::parse(&scenario.studio_version)
            .ok_or("scenario studio_version")?,
        manifest: scenario.manifest_text.clone().into_bytes(),
        files,
    })
}

fn load_scenario(name: &str) -> TestResult<Scenario> {
    let path = fixtures_dir("scenarios/package-verification").join(name);
    Ok(serde_json::from_slice(&std::fs::read(path)?)?)
}

#[test]
fn every_package_verification_scenario_reaches_the_expected_decision() -> TestResult {
    let mut count = 0;
    for entry in std::fs::read_dir(fixtures_dir("scenarios/package-verification"))? {
        let path = entry?.path();
        let scenario: Scenario = serde_json::from_slice(&std::fs::read(&path)?)?;
        let outcome = prepare(&scenario)?.verify();
        let actual = match &outcome {
            Ok(_) => ("activate".to_owned(), None),
            Err(reason) => ("reject".to_owned(), Some(reason.as_str().to_owned())),
        };
        let expected = (scenario.expected_decision, scenario.expected_reason);
        assert_eq!(actual, expected, "{}", path.display());
        count += 1;
    }
    assert_eq!(
        count, 11,
        "scenario corpus changed; review the verification order"
    );
    Ok(())
}

#[test]
fn verified_package_exposes_the_parsed_questions() -> TestResult {
    let verified = prepare(&load_scenario("valid-package-activates.json")?)?
        .verify()
        .map_err(|reason| reason.as_str())?;
    assert_eq!(
        verified.manifest().package_id,
        "pkg-household-objects-1.4.0"
    );
    assert_eq!(verified.manifest().access_tier(), AccessTier::Free);
    let ids: Vec<&str> = verified
        .questions()
        .iter()
        .map(|question| question.id().as_str())
        .collect();
    assert_eq!(
        ids,
        [
            "question-lighter",
            "question-chair-choice",
            "question-cat-image"
        ]
    );
    Ok(())
}

#[test]
fn manifest_with_an_extra_byte_is_rejected_by_size_first() -> TestResult {
    let mut prepared = prepare(&load_scenario("valid-package-activates.json")?)?;
    prepared.manifest.push(b' ');
    assert_eq!(
        prepared.verify().err(),
        Some(RejectReason::ManifestSizeMismatch)
    );
    Ok(())
}

#[test]
fn rejects_public_keys_that_are_not_32_bytes() {
    let mut keys = TrustedSigningKeys::default();
    assert_eq!(
        keys.insert_base64url("short", "AAAA"),
        Err(InvalidPublicKey)
    );
    assert_eq!(keys.insert_base64url("bad", "!!"), Err(InvalidPublicKey));
}

fn fixture_messages(kind: &str, folder: &str) -> TestResult<Vec<(String, Vec<u8>)>> {
    let mut messages = Vec::new();
    for entry in std::fs::read_dir(fixtures_dir(kind).join(folder))? {
        let path = entry?.path();
        let envelope: serde_json::Value = serde_json::from_slice(&std::fs::read(&path)?)?;
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned());
        messages.push((
            name.unwrap_or_default(),
            serde_json::to_vec(&envelope["message"])?,
        ));
    }
    Ok(messages)
}

#[test]
fn typed_manifest_agrees_with_the_schema_fixtures() -> TestResult {
    for (folder, expected_valid) in [("valid", true), ("invalid", false)] {
        for (name, bytes) in fixture_messages("content-package-manifest", folder)? {
            let parsed = PackageManifest::parse(&bytes).is_some();
            assert_eq!(
                parsed, expected_valid,
                "content-package-manifest/{folder}/{name}"
            );
        }
    }
    Ok(())
}

#[test]
fn optional_manifest_fields_reject_null_like_the_schema() -> TestResult {
    let scenario = load_scenario("valid-package-activates.json")?;
    let manifest: serde_json::Value = serde_json::from_str(&scenario.manifest_text)?;
    assert!(PackageManifest::parse(&serde_json::to_vec(&manifest)?).is_some());

    let mut null_tier = manifest.clone();
    null_tier["access_tier"] = serde_json::Value::Null;
    assert!(PackageManifest::parse(&serde_json::to_vec(&null_tier)?).is_none());

    let mut null_asset = manifest;
    null_asset["files"][1]["asset_id"] = serde_json::Value::Null;
    assert!(PackageManifest::parse(&serde_json::to_vec(&null_asset)?).is_none());
    Ok(())
}

#[test]
fn typed_content_agrees_with_the_schema_fixtures() -> TestResult {
    for (folder, expected_valid) in [("valid", true), ("invalid", false)] {
        for (name, bytes) in fixture_messages("game-pack-content", folder)? {
            let parsed = GamePackContent::parse(&bytes).is_some();
            assert_eq!(parsed, expected_valid, "game-pack-content/{folder}/{name}");
        }
    }
    Ok(())
}
