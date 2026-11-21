use super::wire::*;
use live_quiz_domain::{RoundId, RoundState, SessionId};
use live_quiz_game_engine::{CommandId, SessionState, SessionTime};
use std::path::PathBuf;
type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

/// 2026-11-14T12:00:00.015Z, giá trị `processed_at` dùng trong fixture result.
const FIXTURE_PROCESSED_AT: u64 = 1_794_657_600_015;

fn fixtures(schema: &str, validity: &str) -> TestResult<Vec<(String, serde_json::Value)>> {
    let directory = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../contracts/fixtures")
        .join(schema)
        .join(validity);
    let mut loaded = Vec::new();
    for entry in std::fs::read_dir(directory)? {
        let path = entry?.path();
        let fixture: serde_json::Value = serde_json::from_slice(&std::fs::read(&path)?)?;
        let message = fixture
            .get("message")
            .cloned()
            .ok_or("fixture without message")?;
        loaded.push((path.display().to_string(), message));
    }
    assert!(!loaded.is_empty());
    Ok(loaded)
}

#[test]
fn every_valid_command_fixture_parses_and_invalid_ones_are_rejected() -> TestResult {
    for (name, message) in fixtures("game-command", "valid")? {
        let parsed = parse_command(&serde_json::to_vec(&message)?);
        assert!(parsed.is_ok(), "{name}: {parsed:?}");
    }
    for (name, message) in fixtures("game-command", "invalid")? {
        let parsed = parse_command(&serde_json::to_vec(&message)?);
        let expected = if name.contains("missing-command-id") {
            ParseError::Unidentifiable
        } else {
            let code = if name.contains("schema-version-2") {
                ErrorCode::UnsupportedSchemaVersion
            } else {
                ErrorCode::InvalidCommand
            };
            ParseError::Rejected {
                command_id: CommandId::new(message["command_id"].as_str().ok_or("id")?)?,
                code,
            }
        };
        assert_eq!(parsed, Err(expected), "{name}");
    }
    Ok(())
}

#[test]
fn null_optional_fields_non_object_and_bad_json_are_not_accepted() -> TestResult {
    let start = r#""schema_version":1,"command_id":"c","command_type":"start_session","actor":{"role":"control","client_id":"s"},"issued_at":"2026-11-14T12:00:00Z","payload":{"game_pack_id":"p","game_pack_version":"1.0.0"}"#;
    assert!(parse_command(format!("{{{start}}}").as_bytes()).is_ok());
    for body in [
        format!(r#"{{{start},"session_id":null}}"#),
        format!(r#"{{{start},"expected_state":null}}"#),
        format!(r#"{{{start},"issued_at":"2026-11-14T12:00:00+07:00"}}"#),
    ] {
        assert!(
            matches!(
                parse_command(body.as_bytes()),
                Err(ParseError::Rejected {
                    code: ErrorCode::InvalidCommand,
                    ..
                })
            ),
            "{body}"
        );
    }
    for body in ["[]", "{", r#"{"command_id":""}"#, r#"{"command_id":7}"#] {
        assert_eq!(
            parse_command(body.as_bytes()),
            Err(ParseError::Unidentifiable),
            "{body}"
        );
    }
    Ok(())
}

#[test]
fn results_serialize_exactly_like_contract_fixtures() -> TestResult {
    let at = SessionTime::from_unix_millis(FIXTURE_PROCESSED_AT)?;
    let prepare = CommandResult {
        command_id: CommandId::new("cmd-0006")?,
        processed_at: at,
        outcome: CommandOutcome::Accepted(CommandEffect {
            session_id: SessionId::new("session-0001")?,
            round_id: Some(RoundId::new("round-0001")?),
            resulting_state: GameState {
                session_state: SessionState::Active,
                round_state: RoundState::Preparing,
            },
        }),
    };
    let mismatch = CommandResult {
        command_id: CommandId::new("cmd-0202")?,
        processed_at: at,
        outcome: CommandOutcome::Rejected {
            code: ErrorCode::ExpectedStateMismatch,
            actual_state: Some(GameState {
                session_state: SessionState::Active,
                round_state: RoundState::Scoring,
            }),
        },
    };
    let duplicate_rejected = CommandResult::rejected(
        CommandId::new("cmd-0201")?,
        at,
        ErrorCode::InvalidTransition,
    );
    for (file, result, duplicate) in [
        ("accepted-prepare-round", &prepare, false),
        ("rejected-expected-state-mismatch", &mismatch, false),
        ("duplicate-of-rejected", &duplicate_rejected, true),
    ] {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../contracts/fixtures/game-command-result/valid")
            .join(format!("{file}.json"));
        let fixture: serde_json::Value = serde_json::from_slice(&std::fs::read(path)?)?;
        assert_eq!(result.to_json(duplicate), fixture["message"], "{file}");
    }
    Ok(())
}

#[test]
fn every_error_code_has_a_category_from_the_contract_table() {
    let codes = [
        (ErrorCode::InvalidCommand, "validation"),
        (ErrorCode::UnsupportedSchemaVersion, "validation"),
        (ErrorCode::InvalidTransition, "conflict"),
        (ErrorCode::ExpectedStateMismatch, "conflict"),
        (ErrorCode::SessionAlreadyActive, "conflict"),
        (ErrorCode::SessionNotFound, "conflict"),
        (ErrorCode::RoundMismatch, "conflict"),
        (ErrorCode::QuestionNotFound, "conflict"),
        (ErrorCode::NoRemainingQuestions, "conflict"),
        (ErrorCode::CommandIdConflict, "conflict"),
        (ErrorCode::GamePackUnavailable, "unavailable"),
        (ErrorCode::VoiceUnavailable, "unavailable"),
        (ErrorCode::CommandTimeout, "timeout"),
        (ErrorCode::InternalError, "internal"),
    ];
    for (code, category) in codes {
        assert_eq!(code.category(), category, "{}", code.code());
    }
}

#[test]
fn utc_formatting_handles_epoch_leap_day_fixture_and_upper_bound() {
    for (millis, expected) in [
        (0, "1970-01-01T00:00:00.000Z"),
        (951_782_400_000, "2000-02-29T00:00:00.000Z"),
        (FIXTURE_PROCESSED_AT, "2026-11-14T12:00:00.015Z"),
        (253_402_300_799_999, "9999-12-31T23:59:59.999Z"),
    ] {
        assert_eq!(utc_millis(millis), expected);
    }
}
