use live_quiz_game_engine::{
    CommandId, GamePackId, MAX_PACK_TITLE_CHARS, PackVersion, PackageId, PinnedGamePack,
    PinnedGamePackRecord, SessionState, SessionTime,
};
type TestResult = Result<(), Box<dyn std::error::Error>>;
#[test]
fn session_state_vocabulary_matches_shared_contract() -> TestResult {
    let schema: serde_json::Value = serde_json::from_str(include_str!(
        "../../../contracts/json-schema/shared/game-vocabulary.v1.schema.json"
    ))?;
    let states = [
        SessionState::Active,
        SessionState::Paused,
        SessionState::Completed,
        SessionState::Aborted,
    ];
    let serialized: Vec<serde_json::Value> = states
        .into_iter()
        .map(serde_json::to_value)
        .collect::<Result<_, _>>()?;
    assert_eq!(
        serde_json::json!(serialized),
        schema["$defs"]["session_state"]["enum"]
    );
    Ok(())
}
#[test]
fn published_version_ids_and_audit_time_reject_invalid_values() -> TestResult {
    for invalid in [
        "",
        "1.0",
        "01.0.0",
        "1.0.0-beta",
        "1000000000.0.0",
        "１.0.0",
    ] {
        assert!(PackVersion::new(invalid).is_err());
    }
    assert!(PackVersion::new("999999999.0.1").is_ok());
    assert!(CommandId::new("").is_err());
    assert!(CommandId::new("đ".repeat(256)).is_ok());
    assert!(CommandId::new("x".repeat(257)).is_err());
    assert!(SessionTime::from_unix_millis(u64::MAX).is_err());
    assert!(serde_json::from_str::<SessionTime>("-1").is_err());
    Ok(())
}
/// Bộ câu hỏi mang tên dài nhất mà Cloud phát hành được cũng phải chọn chơi được.
#[test]
fn pinned_pack_accepts_every_title_a_manifest_may_carry() -> TestResult {
    let manifest: serde_json::Value = serde_json::from_str(include_str!(
        "../../../contracts/json-schema/content-package-manifest.v1.schema.json"
    ))?;
    assert_eq!(
        manifest["properties"]["title"]["maxLength"],
        MAX_PACK_TITLE_CHARS
    );
    let pinned = |title: String| -> Result<_, Box<dyn std::error::Error>> {
        Ok(PinnedGamePack::try_from(PinnedGamePackRecord {
            package_id: PackageId::new("package-1")?,
            game_pack_id: GamePackId::new("pack-1")?,
            game_pack_version: PackVersion::new("1.0.0")?,
            title,
            total_questions_count: 1,
        }))
    };
    let longest = "đ".repeat(MAX_PACK_TITLE_CHARS);
    assert_eq!(pinned(longest.clone())??.title(), longest);
    assert!(pinned(format!("{longest}đ"))?.is_err());
    assert!(pinned(String::new())?.is_err());
    Ok(())
}
