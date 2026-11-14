//! Dựng domain object cho test qua public API.

use live_quiz_domain::scoring::{
    AnswerWindow, RoundScoring, RoundScoringContext, ScoringRules, score_round,
};
use live_quiz_domain::{
    AnswerEvent, AnswerText, BaseScore, Choice, ChoiceKey, Difficulty, DisplayName, EventId,
    MonotonicMs, Participant, ParticipantKey, Platform, Question, QuestionDuration, QuestionId,
    QuestionRecord, QuestionType, RoundId, UserId,
};

pub type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

pub const ROUND_ID: &str = "round-1";
pub const OPEN_AT_MS: u64 = 100_000;
pub const DURATION_MS: u64 = 10_000;

pub fn question(question_type: QuestionType, answer: &str) -> TestResult<Question> {
    let choices = (question_type == QuestionType::MultipleChoice).then(|| {
        vec![
            Choice {
                choice_key: ChoiceKey::A,
                label: "TABLE".to_owned(),
            },
            Choice {
                choice_key: ChoiceKey::B,
                label: "CHAIR".to_owned(),
            },
        ]
    });
    Ok(Question::try_from(QuestionRecord {
        question_id: QuestionId::new("question-1")?,
        question_type,
        topic: None,
        prompt: "Câu hỏi?".to_owned(),
        answer: answer.to_owned(),
        display_pattern: None,
        choices,
        image_asset_id: None,
        duration_ms: QuestionDuration::from_millis(DURATION_MS)?,
        base_score: BaseScore::new(100)?,
        difficulty: Difficulty::Normal,
        explanation: Some("Lighter có nghĩa là cái bật lửa.".to_owned()),
        is_enabled: true,
    })?)
}

pub fn participant(user: &str) -> TestResult<Participant> {
    let key = ParticipantKey {
        platform: Platform::Youtube,
        user_id: UserId::new(user)?,
    };
    Ok(Participant::new(key, DisplayName::new(user)?, None))
}

/// Comment vào `round` tại `OPEN_AT_MS + offset` (offset âm = trước khi mở).
pub fn comment_in(
    round: &str,
    event: &str,
    user: &str,
    text: &str,
    offset_ms: i64,
) -> TestResult<AnswerEvent> {
    let received = u64::try_from(i64::try_from(OPEN_AT_MS)? + offset_ms)?;
    Ok(AnswerEvent::new(
        EventId::new(event)?,
        RoundId::new(round)?,
        participant(user)?,
        AnswerText::new(text)?,
        MonotonicMs::new(received)?,
    ))
}

pub fn comment(event: &str, user: &str, text: &str, offset_ms: i64) -> TestResult<AnswerEvent> {
    comment_in(ROUND_ID, event, user, text, offset_ms)
}

/// Chấm `answers` cho vòng `round` mở tại `OPEN_AT_MS`.
pub fn score_in(
    round: &str,
    question: &Question,
    rules: ScoringRules,
    answers: &[AnswerEvent],
) -> TestResult<RoundScoring> {
    let round_id = RoundId::new(round)?;
    let window = AnswerWindow::opening_at(MonotonicMs::new(OPEN_AT_MS)?, question.duration())?;
    Ok(score_round(
        RoundScoringContext {
            round_id: &round_id,
            question,
            window,
            rules,
        },
        answers,
    )?)
}

pub fn score_with(
    question: &Question,
    rules: ScoringRules,
    answers: &[AnswerEvent],
) -> TestResult<RoundScoring> {
    score_in(ROUND_ID, question, rules, answers)
}

pub fn score(question: &Question, answers: &[AnswerEvent]) -> TestResult<RoundScoring> {
    score_with(question, ScoringRules::default(), answers)
}
