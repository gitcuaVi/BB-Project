//! Domain type phải đọc được và serialize lại đúng fixture của contracts v1, và từ chối các
//! fixture invalid thuộc phạm vi rule của domain. Dùng chung fixtures với validator TypeScript.

use live_quiz_domain::{LeaderboardEntry, LeaderboardView, Question, RoundResult, RoundState};
use serde::Deserialize;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[derive(Deserialize)]
struct Fixture {
    description: String,
    message: Value,
}

fn fixtures_dir(schema: &str, folder: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../contracts/fixtures")
        .join(schema)
        .join(folder)
}

fn load_fixtures(
    schema: &str,
    folder: &str,
) -> Result<Vec<(String, Fixture)>, Box<dyn std::error::Error>> {
    let mut fixtures = Vec::new();
    for entry in fs::read_dir(fixtures_dir(schema, folder))? {
        let path = entry?.path();
        if path
            .extension()
            .is_some_and(|extension| extension == "json")
        {
            let name = path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            let fixture: Fixture = serde_json::from_str(&fs::read_to_string(&path)?)?;
            fixtures.push((name, fixture));
        }
    }
    fixtures.sort_by(|left, right| left.0.cmp(&right.0));
    if fixtures.is_empty() {
        return Err(format!("no fixtures in {schema}/{folder}").into());
    }
    Ok(fixtures)
}

fn assert_round_trip<T>(label: &str, value: &Value) -> TestResult
where
    T: serde::de::DeserializeOwned + serde::Serialize,
{
    let domain: T =
        serde_json::from_value(value.clone()).map_err(|error| format!("{label}: {error}"))?;
    assert_eq!(
        &serde_json::to_value(&domain)?,
        value,
        "{label} must serialize back to the contract shape"
    );
    Ok(())
}

fn questions(message: &Value) -> Result<&Vec<Value>, Box<dyn std::error::Error>> {
    message["questions"]
        .as_array()
        .ok_or_else(|| "questions must be an array".into())
}

#[test]
fn reads_and_writes_every_valid_game_pack_question() -> TestResult {
    for (name, fixture) in load_fixtures("game-pack-content", "valid")? {
        for question in questions(&fixture.message)? {
            assert_round_trip::<Question>(&name, question)?;
        }
    }
    Ok(())
}

#[test]
fn rejects_invalid_game_pack_questions() -> TestResult {
    for (name, fixture) in load_fixtures("game-pack-content", "invalid")? {
        let questions = questions(&fixture.message)?;
        if questions.is_empty() {
            // Rule cấp package ("ít nhất một câu hỏi"), không phải rule của một Question.
            continue;
        }
        let parsed: Result<Vec<Question>, _> =
            serde_json::from_value(Value::Array(questions.clone()));
        assert!(
            parsed.is_err(),
            "{name} ({}) must be rejected by the domain",
            fixture.description
        );
    }
    Ok(())
}

#[test]
fn reads_and_writes_results_leaderboards_and_round_states_from_snapshots() -> TestResult {
    let mut results_checked = 0;
    let mut entries_checked = 0;
    for (name, fixture) in load_fixtures("game-snapshot", "valid")? {
        let round = &fixture.message["round"];
        if round.is_object() {
            assert_round_trip::<RoundState>(&name, &round["round_state"])?;
            if round.get("result").is_some() {
                assert_round_trip::<RoundResult>(&name, &round["result"])?;
                results_checked += 1;
            }
        }
        if fixture.message["leaderboard"].is_object() {
            assert_round_trip::<LeaderboardView>(&name, &fixture.message["leaderboard"])?;
        }
        if let Some(entries) = fixture.message["leaderboard"]["entries"].as_array() {
            for entry in entries {
                assert_round_trip::<LeaderboardEntry>(&name, entry)?;
                entries_checked += 1;
            }
        }
    }
    assert!(results_checked > 0, "fixtures must cover RoundResult");
    assert!(entries_checked > 0, "fixtures must cover LeaderboardEntry");
    Ok(())
}

#[test]
fn reads_leaderboard_entries_from_overlay_deltas() -> TestResult {
    for (name, fixture) in load_fixtures("overlay-delta", "valid")? {
        let payload = &fixture.message["payload"];
        if let Some(entries) = payload["leaderboard"]["entries"].as_array() {
            for entry in entries {
                assert_round_trip::<LeaderboardEntry>(&name, entry)?;
            }
        }
    }
    Ok(())
}

#[test]
fn rejects_negative_score_and_empty_id_from_json() {
    let negative_score = serde_json::json!({
        "rank": 1,
        "participant": { "platform": "youtube", "platform_user_id": "u-1", "display_name": "A" },
        "total_score": -5,
        "correct_answers_count": 1,
        "total_correct_response_time_ms": 1000
    });
    assert!(serde_json::from_value::<LeaderboardEntry>(negative_score).is_err());

    let empty_id = serde_json::json!({
        "rank": 1,
        "participant": { "platform": "youtube", "platform_user_id": "", "display_name": "A" },
        "total_score": 5,
        "correct_answers_count": 1,
        "total_correct_response_time_ms": 1000
    });
    assert!(serde_json::from_value::<LeaderboardEntry>(empty_id).is_err());
}
