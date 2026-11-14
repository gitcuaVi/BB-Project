//! Property tests cho chấm vòng: không panic với comment Unicode bất kỳ ở mọi loại câu hỏi,
//! và nhân đôi toàn bộ event (connector gửi lại sau reconnect) không đổi kết quả.

mod support;

use live_quiz_domain::scoring::{AnswerOutcome, AnswerRejection};
use live_quiz_domain::{AnswerEvent, AnswerText, EventId, MonotonicMs, QuestionType, RoundId};
use support::builders::{OPEN_AT_MS, ROUND_ID, TestResult, participant, question, score};
use support::{SeededRng, for_each_case, tricky_text};

const CASES: u64 = 1_000;

fn questions() -> TestResult<Vec<live_quiz_domain::Question>> {
    Ok(vec![
        question(QuestionType::ExactWord, "LIGHTER")?,
        question(QuestionType::MultipleChoice, "B")?,
        question(QuestionType::ExactNumber, "8")?,
    ])
}

fn random_comments(rng: &mut SeededRng) -> TestResult<Vec<AnswerEvent>> {
    let mut comments = Vec::new();
    for index in 0..rng.below(30) {
        let mut text = tricky_text(rng);
        if text.is_empty() {
            text.push('x');
        }
        let text: String = text.chars().take(500).collect();
        let offset = rng.below(12_000) as u64;
        comments.push(AnswerEvent::new(
            EventId::new(format!("evt-{index}"))?,
            RoundId::new(ROUND_ID)?,
            participant(&format!("user-{}", rng.below(6)))?,
            AnswerText::new(text)?,
            MonotonicMs::new(OPEN_AT_MS - 1_000 + offset)?,
        ));
    }
    Ok(comments)
}

#[test]
fn scoring_never_panics_and_duplicates_do_not_change_the_result() -> TestResult {
    let questions = questions()?;
    let mut failure = None;
    for_each_case(CASES, |seed, rng| {
        let mut check = || -> TestResult {
            let comments = random_comments(rng)?;
            let mut doubled = comments.clone();
            doubled.extend(comments.iter().cloned());
            for question in &questions {
                let once = score(question, &comments)?;
                let twice = score(question, &doubled)?;
                assert_eq!(twice.result, once.result, "seed {seed}");
                assert_eq!(twice.awards, once.awards, "seed {seed}");
                let duplicates = twice
                    .assessments
                    .iter()
                    .filter(|assessment| {
                        assessment.outcome
                            == AnswerOutcome::Rejected(AnswerRejection::DuplicateEvent)
                    })
                    .count();
                assert_eq!(
                    duplicates,
                    comments.len(),
                    "seed {seed}: each copy rejected once"
                );
            }
            Ok(())
        };
        if failure.is_none() {
            failure = check().err().map(|error| format!("seed {seed}: {error}"));
        }
    });
    assert_eq!(failure, None);
    Ok(())
}
