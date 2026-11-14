//! Leaderboard: tie-break 5 bậc, idempotent theo vòng, atomic, top N, replay và snapshot/restore.

mod support;

use live_quiz_domain::leaderboard::{
    LeaderboardError, LeaderboardSnapshot, MAX_LEADERBOARD_ENTRIES, RoundApplication,
};
use live_quiz_domain::scoring::{
    AnswerWindow, RoundScoringContext, ScoreAward, ScoringRules, score_round,
};
use live_quiz_domain::{
    AnswerEvent, AnswerText, BaseScore, Difficulty, DisplayName, DurationMs, EventId, Leaderboard,
    MonotonicMs, Participant, ParticipantKey, Platform, Question, QuestionDuration, QuestionId,
    QuestionRecord, QuestionType, RoundId, Score, UserId,
};
use support::{SeededRng, for_each_case};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

fn key(user: &str) -> TestResult<ParticipantKey> {
    Ok(ParticipantKey {
        platform: Platform::Youtube,
        user_id: UserId::new(user)?,
    })
}

fn participant(user: &str) -> TestResult<Participant> {
    Ok(Participant::new(key(user)?, DisplayName::new(user)?, None))
}

fn award(user: &str, score: u32, response_ms: u64) -> TestResult<ScoreAward> {
    Ok(ScoreAward {
        participant: participant(user)?,
        event_id: EventId::new(format!("evt-{user}-{score}-{response_ms}"))?,
        received_at: MonotonicMs::new(response_ms)?,
        response_time: DurationMs::new(response_ms)?,
        round_score: Score::new(score)?,
    })
}

fn round(id: &str) -> TestResult<RoundId> {
    Ok(RoundId::new(id)?)
}

fn order(board: &Leaderboard) -> TestResult<Vec<String>> {
    Ok(board
        .ranked()?
        .iter()
        .map(|entry| entry.participant().key().user_id.as_str().to_owned())
        .collect())
}

#[test]
fn higher_total_score_ranks_first() -> TestResult {
    let mut board = Leaderboard::new();
    board.apply_round(
        &round("r1")?,
        &[award("low", 100, 1_000)?, award("high", 140, 2_000)?],
    )?;
    assert_eq!(order(&board)?, ["high", "low"]);
    Ok(())
}

#[test]
fn equal_score_more_correct_answers_ranks_first() -> TestResult {
    let mut board = Leaderboard::new();
    board.apply_round(
        &round("r1")?,
        &[award("one", 200, 1_000)?, award("two", 100, 1_000)?],
    )?;
    board.apply_round(&round("r2")?, &[award("two", 100, 1_000)?])?;
    assert_eq!(order(&board)?, ["two", "one"]);
    Ok(())
}

#[test]
fn equal_score_and_count_lower_total_time_ranks_first() -> TestResult {
    let mut board = Leaderboard::new();
    board.apply_round(
        &round("r1")?,
        &[award("slow", 120, 3_000)?, award("fast", 120, 2_000)?],
    )?;
    assert_eq!(order(&board)?, ["fast", "slow"]);
    Ok(())
}

#[test]
fn full_tie_earlier_participant_ranks_first() -> TestResult {
    let mut board = Leaderboard::new();
    board.record_participation(&participant("zed")?);
    board.record_participation(&participant("amy")?);
    board.apply_round(
        &round("r1")?,
        &[award("amy", 120, 2_000)?, award("zed", 120, 2_000)?],
    )?;
    assert_eq!(order(&board)?, ["zed", "amy"]);
    Ok(())
}

#[test]
fn full_tie_same_join_falls_back_to_platform_user_id() -> TestResult {
    // Chưa record_participation: join order được cấp theo thứ tự award, nên ép hòa bằng hai board.
    let mut board = Leaderboard::new();
    board.apply_round(
        &round("r1")?,
        &[award("bob", 120, 2_000)?, award("amy", 120, 2_000)?],
    )?;
    assert_eq!(
        order(&board)?,
        ["bob", "amy"],
        "join order (award order) decides before user id"
    );

    let snapshot = board.snapshot();
    let mut tied = snapshot.clone();
    for participant in &mut tied.participants {
        participant.join_order = if participant.participant.key().user_id.as_str() == "amy" {
            0
        } else {
            1
        };
    }
    let restored = Leaderboard::restore(tied)?;
    assert_eq!(order(&restored)?, ["amy", "bob"]);
    Ok(())
}

#[test]
fn applying_the_same_round_twice_changes_nothing() -> TestResult {
    let mut board = Leaderboard::new();
    let awards = [award("kyn", 140, 2_000)?];
    assert_eq!(
        board.apply_round(&round("r1")?, &awards)?,
        RoundApplication::Applied
    );
    let after_first = board.clone();
    assert_eq!(
        board.apply_round(&round("r1")?, &awards)?,
        RoundApplication::AlreadyApplied
    );
    assert_eq!(board, after_first);
    Ok(())
}

#[test]
fn duplicate_award_in_round_is_rejected_atomically() -> TestResult {
    let mut board = Leaderboard::new();
    board.apply_round(&round("r1")?, &[award("kyn", 140, 2_000)?])?;
    let before = board.clone();
    let result = board.apply_round(
        &round("r2")?,
        &[
            award("lan", 100, 1_000)?,
            award("kyn", 100, 1_000)?,
            award("kyn", 100, 1_500)?,
        ],
    );
    assert!(matches!(
        result,
        Err(LeaderboardError::DuplicateAwardInRound { .. })
    ));
    assert_eq!(board, before);
    assert!(!board.has_applied(&round("r2")?));
    Ok(())
}

#[test]
fn overflowing_total_score_is_rejected_atomically() -> TestResult {
    let mut board = Leaderboard::new();
    board.apply_round(&round("r1")?, &[award("kyn", 2_147_483_000, 1_000)?])?;
    let before = board.clone();
    let result = board.apply_round(&round("r2")?, &[award("kyn", 1_000, 1_000)?]);
    assert!(matches!(
        result,
        Err(LeaderboardError::StandingOverflow { .. })
    ));
    assert_eq!(board, before);
    Ok(())
}

#[test]
fn previous_rank_reflects_ranking_before_latest_round() -> TestResult {
    let mut board = Leaderboard::new();
    board.apply_round(
        &round("r1")?,
        &[award("kyn", 140, 2_000)?, award("lan", 120, 3_000)?],
    )?;
    board.apply_round(
        &round("r2")?,
        &[award("lan", 150, 0)?, award("new", 100, 9_000)?],
    )?;
    let entries = board.ranked()?;
    let view: Vec<(String, u32, Option<u32>)> = entries
        .iter()
        .map(|entry| {
            (
                entry.participant().key().user_id.as_str().to_owned(),
                entry.rank().get(),
                entry.previous_rank().map(|rank| rank.get()),
            )
        })
        .collect();
    assert_eq!(
        view,
        [
            ("lan".to_owned(), 1, Some(2)),
            ("kyn".to_owned(), 2, Some(1)),
            ("new".to_owned(), 3, None)
        ]
    );
    Ok(())
}

#[test]
fn only_scored_participants_are_ranked() -> TestResult {
    let mut board = Leaderboard::new();
    board.record_participation(&participant("chatter")?);
    board.apply_round(&round("r1")?, &[award("kyn", 140, 2_000)?])?;
    assert_eq!(board.ranked_participants_count(), 1);
    assert_eq!(board.position_of(&key("chatter")?), None);
    assert_eq!(
        board.position_of(&key("kyn")?).map(|rank| rank.get()),
        Some(1)
    );
    Ok(())
}

#[test]
fn display_name_follows_latest_participation_without_changing_identity() -> TestResult {
    let mut board = Leaderboard::new();
    board.apply_round(&round("r1")?, &[award("kyn", 140, 2_000)?])?;
    let renamed = Participant::new(key("kyn")?, DisplayName::new("Kyn mới")?, None);
    board.record_participation(&renamed);
    let entries = board.ranked()?;
    assert_eq!(entries[0].participant().display_name().as_str(), "Kyn mới");
    assert_eq!(entries.len(), 1);
    Ok(())
}

#[test]
fn top_limits_entries_and_reports_total_ranked() -> TestResult {
    let mut board = Leaderboard::new();
    let awards: Vec<ScoreAward> = (0..60_u32)
        .map(|index| award(&format!("user-{index:02}"), 100 + index, 1_000))
        .collect::<TestResult<_>>()?;
    board.apply_round(&round("r1")?, &awards)?;
    let top3 = board.top(3)?;
    assert_eq!(top3.entries().len(), 3);
    assert_eq!(top3.ranked_participants_count().get(), 60);
    assert_eq!(
        top3.entries()[0].participant().key().user_id.as_str(),
        "user-59"
    );
    assert_eq!(board.top(1_000)?.entries().len(), MAX_LEADERBOARD_ENTRIES);
    Ok(())
}

// ---------- replay và snapshot ----------

const ANSWERS: &[&str] = &["lighter", "LIGHTER", "lightr", "hello"];

fn question() -> TestResult<Question> {
    Ok(Question::try_from(QuestionRecord {
        question_id: QuestionId::new("question-1")?,
        question_type: QuestionType::ExactWord,
        topic: None,
        prompt: "Cái bật lửa tiếng Anh là gì?".to_owned(),
        answer: "LIGHTER".to_owned(),
        display_pattern: None,
        choices: None,
        image_asset_id: None,
        duration_ms: QuestionDuration::from_millis(10_000)?,
        base_score: BaseScore::new(100)?,
        difficulty: Difficulty::Normal,
        explanation: None,
        is_enabled: true,
    })?)
}

/// Một phiên giả lập: danh sách (round_id, comments) sinh bằng seed.
fn random_session(rng: &mut SeededRng) -> TestResult<Vec<(RoundId, Vec<AnswerEvent>)>> {
    let mut rounds = Vec::new();
    for round_index in 0..(1 + rng.below(6)) {
        let round_id = RoundId::new(format!("round-{round_index}"))?;
        let open_at = 100_000 * (round_index as u64 + 1);
        let mut comments = Vec::new();
        for comment_index in 0..rng.below(25) {
            let user = format!("user-{}", rng.below(10));
            comments.push(AnswerEvent::new(
                EventId::new(format!("evt-{round_index}-{comment_index}"))?,
                round_id.clone(),
                participant(&user)?,
                AnswerText::new(rng.pick(ANSWERS))?,
                MonotonicMs::new(open_at + rng.below(10_000) as u64)?,
            ));
        }
        rounds.push((round_id, comments));
    }
    Ok(rounds)
}

fn play(
    board: &mut Leaderboard,
    question: &Question,
    rounds: &[(RoundId, Vec<AnswerEvent>)],
) -> TestResult {
    for (round_index, (round_id, comments)) in rounds.iter().enumerate() {
        for comment in comments {
            board.record_participation(comment.participant());
        }
        let window = AnswerWindow::opening_at(
            MonotonicMs::new(100_000 * (round_index as u64 + 1))?,
            question.duration(),
        )?;
        let scoring = score_round(
            RoundScoringContext {
                round_id,
                question,
                window,
                rules: ScoringRules::default(),
            },
            comments,
        )?;
        board.apply_round(round_id, &scoring.awards)?;
    }
    Ok(())
}

#[test]
fn replaying_the_same_event_log_gives_the_same_ranking() -> TestResult {
    let question = question()?;
    let mut failure = None;
    for_each_case(500, |seed, rng| {
        let mut check = || -> TestResult {
            let session = random_session(rng)?;
            let mut original = Leaderboard::new();
            play(&mut original, &question, &session)?;
            let mut replayed = Leaderboard::new();
            play(&mut replayed, &question, &session)?;
            assert_eq!(replayed.ranked()?, original.ranked()?, "seed {seed}");
            assert_eq!(replayed.snapshot(), original.snapshot(), "seed {seed}");

            // Replay lặp toàn bộ log (retry sau crash) không cộng điểm lần hai.
            play(&mut replayed, &question, &session)?;
            assert_eq!(
                replayed.ranked()?,
                original.ranked()?,
                "seed {seed}: double replay"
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

#[test]
fn restoring_a_snapshot_mid_session_continues_identically() -> TestResult {
    let question = question()?;
    let mut failure = None;
    for_each_case(500, |seed, rng| {
        let mut check = || -> TestResult {
            let session = random_session(rng)?;
            let split = rng.below(session.len() + 1);
            let mut continuous = Leaderboard::new();
            play(&mut continuous, &question, &session)?;

            let mut before_crash = Leaderboard::new();
            play(&mut before_crash, &question, &session[..split])?;
            let json = serde_json::to_string(&before_crash.snapshot())?;
            let mut restored =
                Leaderboard::restore(serde_json::from_str::<LeaderboardSnapshot>(&json)?)?;
            // Sau restart, Engine replay lại toàn bộ log; các vòng đã cộng phải bị bỏ qua.
            play(&mut restored, &question, &session)?;
            assert_eq!(
                restored.ranked()?,
                continuous.ranked()?,
                "seed {seed}, split {split}"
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

#[test]
fn restore_rejects_inconsistent_snapshots() -> TestResult {
    let mut board = Leaderboard::new();
    board.apply_round(
        &round("r1")?,
        &[award("kyn", 140, 2_000)?, award("lan", 120, 3_000)?],
    )?;
    board.apply_round(&round("r2")?, &[award("lan", 150, 0)?])?;
    let valid = board.snapshot();
    assert_eq!(Leaderboard::restore(valid.clone())?, board);

    let mut duplicate_participant = valid.clone();
    let mut copy = duplicate_participant.participants[0].clone();
    copy.join_order = 99;
    duplicate_participant.participants.push(copy);
    duplicate_participant.next_join_order = 100;
    assert!(Leaderboard::restore(duplicate_participant).is_err());

    let mut reused_join_order = valid.clone();
    reused_join_order.participants[1].join_order = reused_join_order.participants[0].join_order;
    assert!(Leaderboard::restore(reused_join_order).is_err());

    let mut score_without_answers = valid.clone();
    score_without_answers.participants[0].correct_answers_count = live_quiz_domain::Count::ZERO;
    assert!(Leaderboard::restore(score_without_answers).is_err());

    let mut unknown_version = valid;
    unknown_version.snapshot_version = 2;
    assert!(Leaderboard::restore(unknown_version).is_err());
    Ok(())
}
