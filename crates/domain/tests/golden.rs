//! Golden tests: một phiên cố định phải sinh đúng `RoundResult` và leaderboard đã khóa trong
//! `tests/golden/*.json`. Đổi rule chấm/tie-break sẽ làm test fail, buộc review diff.
//!
//! Cập nhật có chủ đích: `UPDATE_GOLDEN=1 cargo test -p live-quiz-domain --test golden`.

mod support;

use live_quiz_domain::scoring::ScoringRules;
use live_quiz_domain::{Leaderboard, QuestionType, RoundId};
use serde_json::{Value, json};
use std::path::PathBuf;
use support::builders::{TestResult, comment_in, question, score_in};

fn assert_golden(name: &str, actual: &Value) -> TestResult {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/golden")
        .join(name);
    if std::env::var_os("UPDATE_GOLDEN").is_some() {
        std::fs::write(
            &path,
            format!("{}\n", serde_json::to_string_pretty(actual)?),
        )?;
        return Ok(());
    }
    let stored =
        std::fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    let expected: Value = serde_json::from_str(&stored)?;
    assert_eq!(
        actual, &expected,
        "golden {name} changed; review, then rerun with UPDATE_GOLDEN=1 if intended"
    );
    Ok(())
}

/// Ba vòng gồm: hai người đúng cùng ms (thắng theo event_id), đáp án sai trước rồi đúng,
/// comment muộn 1 ms, chat không mất lượt ở multiple choice và một vòng không ai đúng.
fn three_round_session() -> TestResult<Value> {
    let lighter = question(QuestionType::ExactWord, "LIGHTER")?;
    let chair = question(QuestionType::MultipleChoice, "B")?;
    let rounds = [
        (
            "round-1",
            &lighter,
            vec![
                comment_in("round-1", "e1", "kyn", "lighter", 2_000)?,
                comment_in("round-1", "e0", "lan", "LIGHTER", 2_000)?,
                comment_in("round-1", "e2", "minh", "lightr", 1_000)?,
                comment_in("round-1", "e3", "minh", "lighter", 1_500)?,
                comment_in("round-1", "e4", "an", "lighter", 10_001)?,
            ],
        ),
        (
            "round-2",
            &chair,
            vec![
                comment_in("round-2", "e5", "minh", "b", 500)?,
                comment_in("round-2", "e6", "kyn", "haha", 600)?,
                comment_in("round-2", "e7", "kyn", "B", 4_000)?,
                comment_in("round-2", "e8", "an", "a", 100)?,
            ],
        ),
        (
            "round-3",
            &lighter,
            vec![comment_in("round-3", "e9", "an", "x", 100)?],
        ),
    ];

    let mut board = Leaderboard::new();
    let mut results = Vec::new();
    for (round, question, comments) in &rounds {
        for comment in comments {
            board.record_participation(comment.participant());
        }
        let scoring = score_in(round, question, ScoringRules::default(), comments)?;
        board.apply_round(&RoundId::new(*round)?, &scoring.awards)?;
        let reason_codes: Vec<Value> = scoring
            .assessments
            .iter()
            .map(|assessment| {
                let outcome = match assessment.outcome {
                    live_quiz_domain::scoring::AnswerOutcome::Correct { round_score, .. } => {
                        format!("correct:{}", u32::from(round_score))
                    }
                    live_quiz_domain::scoring::AnswerOutcome::Rejected(rejection) => {
                        rejection.code().to_owned()
                    }
                };
                json!([assessment.event_id, outcome])
            })
            .collect();
        results.push(
            json!({ "round_id": round, "assessments": reason_codes, "result": scoring.result }),
        );
    }
    Ok(json!({ "rounds": results, "leaderboard": board.top(10)? }))
}

#[test]
fn three_round_session_matches_golden() -> TestResult {
    assert_golden("three-round-session.json", &three_round_session()?)
}
