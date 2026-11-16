use live_quiz_game_engine::{CommandId, PackVersion, SessionState, SessionTime};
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
