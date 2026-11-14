//! Coverage reason code: một vòng thật qua `score_round` phải sinh ra được mọi reason code
//! có thể chạm tới từ `AnswerEvent`.

mod support;

use live_quiz_domain::NormalizationRejection;
use live_quiz_domain::QuestionType;
use live_quiz_domain::scoring::{AnswerOutcome, AnswerRejection};
use std::collections::BTreeSet;
use support::builders::{DURATION_MS, TestResult, comment, comment_in, question, score};

/// Mọi biến thể của `AnswerRejection`. Thêm biến thể mới mà quên ở đây → test
/// `every_variant_is_listed` không biên dịch được nhờ match exhaustive.
fn all_rejections() -> Vec<AnswerRejection> {
    vec![
        AnswerRejection::WrongAnswer,
        AnswerRejection::NotAnAnswer(NormalizationRejection::InputTooLong),
        AnswerRejection::NotAnAnswer(NormalizationRejection::EmptyAfterTrim),
        AnswerRejection::NotAnAnswer(NormalizationRejection::InvalidFormat),
        AnswerRejection::AlreadyAnswered,
        AnswerRejection::BeforeWindow,
        AnswerRejection::AfterWindow,
        AnswerRejection::OtherRound,
        AnswerRejection::DuplicateEvent,
    ]
}

#[test]
fn every_variant_is_listed() {
    for rejection in all_rejections() {
        // Match exhaustive: compile error nếu enum có biến thể chưa liệt kê ở trên.
        match rejection {
            AnswerRejection::WrongAnswer
            | AnswerRejection::NotAnAnswer(
                NormalizationRejection::InputTooLong
                | NormalizationRejection::EmptyAfterTrim
                | NormalizationRejection::InvalidFormat,
            )
            | AnswerRejection::AlreadyAnswered
            | AnswerRejection::BeforeWindow
            | AnswerRejection::AfterWindow
            | AnswerRejection::OtherRound
            | AnswerRejection::DuplicateEvent => {}
        }
    }
}

fn produced_codes(scoring: &live_quiz_domain::scoring::RoundScoring) -> BTreeSet<&'static str> {
    scoring
        .assessments
        .iter()
        .filter_map(|assessment| match assessment.outcome {
            AnswerOutcome::Rejected(rejection) => Some(rejection.code()),
            AnswerOutcome::Correct { .. } => None,
        })
        .collect()
}

#[test]
fn a_real_round_produces_every_reachable_reason_code() -> TestResult {
    let late = i64::try_from(DURATION_MS)? + 1;
    let exact_word = question(QuestionType::ExactWord, "LIGHTER")?;
    let word_round = score(
        &exact_word,
        &[
            comment("wrong", "a", "lightr", 1_000)?,
            comment("again", "a", "lighter", 2_000)?,
            comment("empty", "b", "   ", 1_000)?,
            comment("early", "c", "lighter", -1)?,
            comment("late", "d", "lighter", late)?,
            comment_in("round-0", "other", "e", "lighter", 1_000)?,
            comment("dup", "f", "lighter", 3_000)?,
            comment("dup", "f", "lighter", 3_000)?,
        ],
    )?;
    let choice = question(QuestionType::MultipleChoice, "B")?;
    let choice_round = score(&choice, &[comment("format", "g", "haha", 1_000)?])?;

    let mut produced = produced_codes(&word_round);
    produced.extend(produced_codes(&choice_round));

    // InputTooLong không chạm tới được từ AnswerEvent: AnswerText ≤ 500 code point ≤ 2.000 byte,
    // đúng bằng giới hạn normalizer. Nó được test trực tiếp ở normalization (unit + property).
    let unreachable = AnswerRejection::NotAnAnswer(NormalizationRejection::InputTooLong).code();
    let expected: BTreeSet<&str> = all_rejections()
        .into_iter()
        .map(AnswerRejection::code)
        .filter(|code| *code != unreachable)
        .collect();
    assert_eq!(produced, expected);
    Ok(())
}

#[test]
fn reason_codes_are_unique_snake_case() {
    let codes: Vec<&str> = all_rejections()
        .into_iter()
        .map(AnswerRejection::code)
        .collect();
    let unique: BTreeSet<&str> = codes.iter().copied().collect();
    assert_eq!(unique.len(), codes.len());
    assert!(codes.iter().all(|code| {
        !code.is_empty()
            && code
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte == b'_')
    }));
}
