//! Chấm một vòng: cửa sổ inclusive, first-answer policy, người nhanh nhất, reason code và
//! tính deterministic khi đổi thứ tự hoặc gửi lặp event.

mod support;

use live_quiz_domain::normalization::NumberLocale;
use live_quiz_domain::scoring::{
    AnswerOutcome, AnswerPolicy, AnswerRejection, AnswerWindow, RoundScoring, RoundScoringContext,
    ScoringRules, score_round,
};
use live_quiz_domain::{
    AnswerEvent, AnswerText, BaseScore, Choice, ChoiceKey, Difficulty, DisplayName, EventId,
    MonotonicMs, Participant, ParticipantKey, Platform, Question, QuestionDuration, QuestionId,
    QuestionRecord, QuestionType, RoundId, UserId,
};
use std::collections::HashSet;
use support::{SeededRng, for_each_case};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

const OPEN_AT: u64 = 100_000;
const DURATION_MS: u64 = 10_000;

fn question(question_type: QuestionType, answer: &str) -> TestResult<Question> {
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
        explanation: Some("Giải thích.".to_owned()),
        is_enabled: true,
    })?)
}

fn participant(user: &str) -> TestResult<Participant> {
    let key = ParticipantKey {
        platform: Platform::Youtube,
        user_id: UserId::new(user)?,
    };
    Ok(Participant::new(key, DisplayName::new(user)?, None))
}

fn comment(event: &str, user: &str, text: &str, at_offset_ms: u64) -> TestResult<AnswerEvent> {
    Ok(AnswerEvent::new(
        EventId::new(event)?,
        RoundId::new("round-1")?,
        participant(user)?,
        AnswerText::new(text)?,
        MonotonicMs::new(OPEN_AT + at_offset_ms)?,
    ))
}

fn score(question: &Question, answers: &[AnswerEvent]) -> TestResult<RoundScoring> {
    let round_id = RoundId::new("round-1")?;
    let window = AnswerWindow::opening_at(MonotonicMs::new(OPEN_AT)?, question.duration())?;
    let context = RoundScoringContext {
        round_id: &round_id,
        question,
        window,
        rules: ScoringRules::default(),
    };
    Ok(score_round(context, answers)?)
}

fn outcome_of(scoring: &RoundScoring, event: &str) -> Option<AnswerOutcome> {
    scoring
        .assessments
        .iter()
        .find(|assessment| assessment.event_id.as_str() == event)
        .map(|assessment| assessment.outcome)
}

fn rejection_of(scoring: &RoundScoring, event: &str) -> Option<AnswerRejection> {
    match outcome_of(scoring, event)? {
        AnswerOutcome::Rejected(rejection) => Some(rejection),
        AnswerOutcome::Correct { .. } => None,
    }
}

fn winner_id(scoring: &RoundScoring) -> Option<String> {
    scoring
        .result
        .winner()
        .map(|winner| winner.participant().key().user_id.as_str().to_owned())
}

#[test]
fn fastest_correct_answer_wins_with_plan_score() -> TestResult {
    let question = question(QuestionType::ExactWord, "LIGHTER")?;
    let scoring = score(
        &question,
        &[
            comment("evt-3", "minh", "Lighter", 4_000)?,
            comment("evt-1", "kyn", " lighter ", 2_000)?,
            comment("evt-2", "lan", "lightr", 1_000)?,
        ],
    )?;
    assert_eq!(winner_id(&scoring).as_deref(), Some("kyn"));
    let winner = scoring.result.winner().ok_or("winner expected")?;
    assert_eq!(u32::from(winner.round_score()), 140);
    assert_eq!(winner.response_time().get(), 2_000);
    assert_eq!(
        rejection_of(&scoring, "evt-2"),
        Some(AnswerRejection::WrongAnswer)
    );
    let counts = scoring.result.counts();
    assert_eq!(
        (
            counts.correct_users_count.get(),
            counts.unique_participants_count.get(),
            counts.accepted_comment_count.get()
        ),
        (2, 3, 3)
    );
    assert_eq!(scoring.result.answer(), "LIGHTER");
    Ok(())
}

#[test]
fn same_millisecond_tie_is_broken_by_event_id() -> TestResult {
    let question = question(QuestionType::ExactWord, "LIGHTER")?;
    let scoring = score(
        &question,
        &[
            comment("evt-b", "lan", "lighter", 2_000)?,
            comment("evt-a", "kyn", "lighter", 2_000)?,
        ],
    )?;
    assert_eq!(winner_id(&scoring).as_deref(), Some("kyn"));
    Ok(())
}

#[test]
fn window_boundaries_are_inclusive_and_outside_comments_do_not_count() -> TestResult {
    let question = question(QuestionType::ExactWord, "LIGHTER")?;
    let open = OPEN_AT;
    let close = OPEN_AT + DURATION_MS;
    let early = AnswerEvent::new(
        EventId::new("early")?,
        RoundId::new("round-1")?,
        participant("a")?,
        AnswerText::new("lighter")?,
        MonotonicMs::new(open - 1)?,
    );
    let late = AnswerEvent::new(
        EventId::new("late")?,
        RoundId::new("round-1")?,
        participant("b")?,
        AnswerText::new("lighter")?,
        MonotonicMs::new(close + 1)?,
    );
    let scoring = score(
        &question,
        &[
            early,
            late,
            comment("at-open", "c", "lighter", 0)?,
            comment("at-close", "d", "lighter", DURATION_MS)?,
        ],
    )?;
    assert_eq!(
        rejection_of(&scoring, "early"),
        Some(AnswerRejection::BeforeWindow)
    );
    assert_eq!(
        rejection_of(&scoring, "late"),
        Some(AnswerRejection::AfterWindow)
    );
    assert!(
        matches!(outcome_of(&scoring, "at-open"), Some(AnswerOutcome::Correct { round_score, .. }) if u32::from(round_score) == 150)
    );
    assert!(
        matches!(outcome_of(&scoring, "at-close"), Some(AnswerOutcome::Correct { round_score, .. }) if u32::from(round_score) == 100)
    );
    assert_eq!(scoring.result.counts().accepted_comment_count.get(), 2);
    Ok(())
}

#[test]
fn rejects_second_answer_when_first_answer_policy_is_enabled() -> TestResult {
    let question = question(QuestionType::ExactWord, "LIGHTER")?;
    let scoring = score(
        &question,
        &[
            comment("evt-1", "kyn", "hello", 1_000)?,
            comment("evt-2", "kyn", "lighter", 2_000)?,
        ],
    )?;
    assert_eq!(
        rejection_of(&scoring, "evt-1"),
        Some(AnswerRejection::WrongAnswer)
    );
    assert_eq!(
        rejection_of(&scoring, "evt-2"),
        Some(AnswerRejection::AlreadyAnswered)
    );
    assert!(scoring.awards.is_empty());
    assert_eq!(scoring.result.winner(), None);
    Ok(())
}

#[test]
fn chat_that_is_not_an_answer_does_not_use_up_the_attempt() -> TestResult {
    let question = question(QuestionType::MultipleChoice, "B")?;
    let scoring = score(
        &question,
        &[
            comment("evt-1", "kyn", "haha", 1_000)?,
            comment("evt-2", "kyn", "b", 2_000)?,
        ],
    )?;
    assert_eq!(
        rejection_of(&scoring, "evt-1"),
        Some(AnswerRejection::NotAnAnswer(
            live_quiz_domain::NormalizationRejection::InvalidFormat
        ))
    );
    assert!(matches!(
        outcome_of(&scoring, "evt-2"),
        Some(AnswerOutcome::Correct { .. })
    ));
    Ok(())
}

#[test]
fn exact_number_uses_session_locale() -> TestResult {
    let question = question(QuestionType::ExactNumber, "3.14")?;
    let round_id = RoundId::new("round-1")?;
    let window = AnswerWindow::opening_at(MonotonicMs::new(OPEN_AT)?, question.duration())?;
    let rules = ScoringRules::new(50, AnswerPolicy::FirstAnswerOnly, NumberLocale::Vietnamese)?;
    let scoring = score_round(
        RoundScoringContext {
            round_id: &round_id,
            question: &question,
            window,
            rules,
        },
        &[comment("evt-1", "kyn", "3,140", 1_000)?],
    )?;
    assert_eq!(winner_id(&scoring).as_deref(), Some("kyn"));
    Ok(())
}

#[test]
fn duplicate_event_is_scored_once() -> TestResult {
    let question = question(QuestionType::ExactWord, "LIGHTER")?;
    let answer = comment("evt-1", "kyn", "lighter", 1_000)?;
    let scoring = score(&question, &[answer.clone(), answer])?;
    assert_eq!(scoring.awards.len(), 1);
    assert_eq!(
        scoring
            .assessments
            .iter()
            .filter(|assessment| assessment.outcome
                == AnswerOutcome::Rejected(AnswerRejection::DuplicateEvent))
            .count(),
        1
    );
    assert_eq!(scoring.result.counts().accepted_comment_count.get(), 1);
    Ok(())
}

#[test]
fn comment_for_another_round_is_rejected() -> TestResult {
    let question = question(QuestionType::ExactWord, "LIGHTER")?;
    let other = AnswerEvent::new(
        EventId::new("evt-1")?,
        RoundId::new("round-0")?,
        participant("kyn")?,
        AnswerText::new("lighter")?,
        MonotonicMs::new(OPEN_AT + 1)?,
    );
    let scoring = score(&question, &[other])?;
    assert_eq!(
        rejection_of(&scoring, "evt-1"),
        Some(AnswerRejection::OtherRound)
    );
    assert_eq!(scoring.result.counts().unique_participants_count.get(), 0);
    Ok(())
}

#[test]
fn every_rejection_has_a_distinct_stable_reason_code() {
    use live_quiz_domain::NormalizationRejection as Normalization;
    let all = [
        AnswerRejection::WrongAnswer,
        AnswerRejection::NotAnAnswer(Normalization::InputTooLong),
        AnswerRejection::NotAnAnswer(Normalization::EmptyAfterTrim),
        AnswerRejection::NotAnAnswer(Normalization::InvalidFormat),
        AnswerRejection::AlreadyAnswered,
        AnswerRejection::BeforeWindow,
        AnswerRejection::AfterWindow,
        AnswerRejection::OtherRound,
        AnswerRejection::DuplicateEvent,
    ];
    let codes: HashSet<&str> = all.iter().map(|rejection| rejection.code()).collect();
    assert_eq!(codes.len(), all.len());
    assert!(codes.iter().all(|code| {
        code.chars()
            .all(|character| character.is_ascii_lowercase() || character == '_')
    }));
}

const TEXTS: &[&str] = &[
    "lighter",
    " LIGHTER ",
    "lightr",
    "a lighter",
    "🔥",
    "hello",
    "LiGhTeR",
];

fn random_answers(rng: &mut SeededRng) -> TestResult<Vec<AnswerEvent>> {
    let count = rng.below(40);
    let mut answers = Vec::with_capacity(count);
    for index in 0..count {
        let user = format!("user-{}", rng.below(8));
        let event = format!("evt-{}", rng.below(30));
        // Có cả comment trước/sau cửa sổ.
        let offset = rng.below(12_000) as i64 - 1_000;
        let received = u64::try_from(i64::try_from(OPEN_AT)? + offset)?;
        let text = rng.pick(TEXTS);
        let round = if index % 13 == 0 {
            "round-0"
        } else {
            "round-1"
        };
        answers.push(AnswerEvent::new(
            EventId::new(event)?,
            RoundId::new(round)?,
            participant(&user)?,
            AnswerText::new(text)?,
            MonotonicMs::new(received)?,
        ));
    }
    Ok(answers)
}

#[test]
fn result_is_independent_of_input_order_and_each_user_scores_at_most_once() -> TestResult {
    let question = question(QuestionType::ExactWord, "LIGHTER")?;
    let mut failure = None;
    for_each_case(2_000, |seed, rng| {
        let mut check = || -> TestResult {
            let answers = random_answers(rng)?;
            let baseline = score(&question, &answers)?;
            let mut reversed = answers.clone();
            reversed.reverse();
            let mut shuffled = answers.clone();
            for index in (1..shuffled.len()).rev() {
                shuffled.swap(index, rng.below(index + 1));
            }
            assert_eq!(
                score(&question, &reversed)?,
                baseline,
                "seed {seed}: reversed input"
            );
            assert_eq!(
                score(&question, &shuffled)?,
                baseline,
                "seed {seed}: shuffled input"
            );

            let awarded: HashSet<_> = baseline
                .awards
                .iter()
                .map(|award| award.participant.key())
                .collect();
            assert_eq!(
                awarded.len(),
                baseline.awards.len(),
                "seed {seed}: one award per user"
            );
            let max_score = 100 + 50;
            assert!(
                baseline
                    .awards
                    .iter()
                    .all(|award| (100..=max_score).contains(&u32::from(award.round_score))),
                "seed {seed}"
            );
            assert_eq!(
                baseline.awards.len(),
                baseline.result.counts().correct_users_count.get() as usize,
                "seed {seed}"
            );
            Ok(())
        };
        if failure.is_none() {
            failure = check().err().map(|error| format!("seed {seed}: {error}"));
        }
    });
    assert_eq!(failure, None);
    Ok(())
}
