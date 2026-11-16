mod support;

use live_quiz_domain::recovery::{EventSequence, SettledSession};
use live_quiz_domain::repository::RoundSettlement;
use live_quiz_domain::scoring::ScoringRules;
use live_quiz_domain::{Leaderboard, QuestionType, RoundId, SessionId};
use support::SeededRng;
use support::builders::{TestResult, comment_in, question, score_in};

fn sequence(value: usize) -> TestResult<EventSequence> {
    Ok(EventSequence::new(value as u64)?)
}

fn journal(seed: u64, rounds: usize) -> TestResult<(Vec<RoundSettlement>, Leaderboard)> {
    let mut random = SeededRng::new(seed);
    let mut board = Leaderboard::new();
    let mut settlements = Vec::new();
    let question = question(QuestionType::ExactWord, "LIGHTER")?;
    for number in 1..=rounds {
        let round = format!("round-{number}");
        let mut comments = Vec::new();
        for index in 0..random.below(20) {
            let user = format!("viewer-{}", random.below(8));
            let answer = random.pick(&["lighter", "LIGHTER", "wrong", "BẬT LỬA"]);
            let comment = comment_in(
                &round,
                &format!("event-{number}-{index}"),
                &user,
                answer,
                random.below(10_001) as i64,
            )?;
            board.record_participation(comment.participant());
            comments.push(comment);
        }
        let scoring = score_in(&round, &question, ScoringRules::default(), &comments)?;
        let round_id = RoundId::new(round)?;
        board.apply_round(&round_id, &scoring.awards)?;
        settlements.push(RoundSettlement::new(
            SessionId::new("session-1")?,
            round_id,
            scoring.result,
            &board,
        )?);
    }
    Ok((settlements, board))
}

#[test]
fn sequence_is_bounded_and_zero_only_represents_an_empty_journal() -> TestResult {
    assert_eq!(EventSequence::ZERO.next()?, sequence(1)?);
    let max = EventSequence::new(9_007_199_254_740_991)?;
    assert!(max.next().is_err());
    assert!(EventSequence::new(u64::MAX).is_err());
    assert!(serde_json::from_str::<EventSequence>("-1").is_err());
    assert!(serde_json::from_str::<EventSequence>("9007199254740992").is_err());
    Ok(())
}

#[test]
fn settlement_v1_shape_round_trips_and_unknown_payload_fields_are_rejected() -> TestResult {
    let (journal, _) = journal(1, 1)?;
    let payload = serde_json::to_string(&journal[0])?;
    assert_eq!(
        serde_json::from_str::<RoundSettlement>(&payload)?,
        journal[0]
    );
    let mut value = serde_json::to_value(&journal[0])?;
    value["raw_comment"] = "untrusted".into();
    assert!(serde_json::from_value::<RoundSettlement>(value).is_err());
    Ok(())
}

#[test]
fn replay_rejects_duplicate_gap_foreign_session_and_out_of_order_without_mutation() -> TestResult {
    let (journal, _) = journal(2, 2)?;
    let mut state = SettledSession::new(SessionId::new("session-1")?);
    let original = state.clone();
    assert!(state.replay(sequence(0)?, &journal[0]).is_err());
    assert!(state.replay(sequence(2)?, &journal[0]).is_err());
    assert!(state.replay(sequence(1)?, &journal[1]).is_err());
    assert_eq!(state, original);
    let foreign = RoundSettlement::new(
        SessionId::new("other-session")?,
        journal[0].round_id().clone(),
        journal[0].result().clone(),
        &Leaderboard::restore(journal[0].leaderboard().clone())?,
    )?;
    assert!(state.replay(sequence(1)?, &foreign).is_err());
    assert_eq!(state, original);
    state.replay(sequence(1)?, &journal[0])?;
    let original = state.clone();
    assert!(state.replay(sequence(1)?, &journal[0]).is_err());
    assert!(state.replay(sequence(2)?, &journal[0]).is_err());
    assert_eq!(state, original);
    Ok(())
}

#[test]
fn deserialize_rejects_inconsistent_settlement_and_session_snapshots() -> TestResult {
    let (journal, _) = journal(3, 2)?;
    let mut receipt = serde_json::to_value(&journal[0])?;
    receipt["leaderboard"]["applied_round_ids"] = serde_json::json!([]);
    assert!(serde_json::from_value::<RoundSettlement>(receipt).is_err());
    let mut state = SettledSession::new(SessionId::new("session-1")?);
    state.replay(sequence(1)?, &journal[0])?;
    for field in ["last_event_sequence", "results", "leaderboard"] {
        let mut value = serde_json::to_value(&state)?;
        match field {
            "last_event_sequence" => value[field] = 0.into(),
            "results" => value[field] = serde_json::json!({}),
            _ => value[field]["snapshot_version"] = 2.into(),
        }
        assert!(
            serde_json::from_value::<SettledSession>(value).is_err(),
            "{field}"
        );
    }
    Ok(())
}

#[test]
fn replay_refuses_leaderboard_missing_a_previously_settled_round() -> TestResult {
    let (journal, _) = journal(4, 2)?;
    let mut state = SettledSession::new(SessionId::new("session-1")?);
    state.replay(sequence(1)?, &journal[0])?;
    let original = state.clone();
    let mut isolated = Leaderboard::new();
    isolated.apply_round(journal[1].round_id(), &[])?;
    let stale = RoundSettlement::new(
        SessionId::new("session-1")?,
        journal[1].round_id().clone(),
        journal[1].result().clone(),
        &isolated,
    )?;
    assert!(state.replay(sequence(2)?, &stale).is_err());
    assert_eq!(state, original);
    Ok(())
}

#[test]
fn seeded_snapshot_and_tail_replay_preserve_results_rankings_and_join_order() -> TestResult {
    for seed in 1..=250 {
        let rounds = 1 + (seed % 12) as usize;
        let (journal, board) = journal(seed, rounds)?;
        let mut uninterrupted = SettledSession::new(SessionId::new("session-1")?);
        for (index, settlement) in journal.iter().enumerate() {
            uninterrupted.replay(sequence(index + 1)?, settlement)?;
        }
        assert_eq!(
            uninterrupted.leaderboard(),
            &board.snapshot(),
            "seed {seed}"
        );
        for cut in [0, rounds / 2, rounds] {
            let mut restored = SettledSession::new(SessionId::new("session-1")?);
            for (index, settlement) in journal.iter().enumerate().take(cut) {
                restored.replay(sequence(index + 1)?, settlement)?;
            }
            restored = serde_json::from_str(&serde_json::to_string(&restored)?)?;
            for (index, settlement) in journal.iter().enumerate().skip(cut) {
                let settlement =
                    serde_json::from_str::<RoundSettlement>(&serde_json::to_string(settlement)?)?;
                restored.replay(sequence(index + 1)?, &settlement)?;
            }
            assert_eq!(restored, uninterrupted, "seed {seed}, cut {cut}");
            assert_eq!(
                Leaderboard::restore(restored.leaderboard().clone())?.ranked()?,
                board.ranked()?,
                "seed {seed}, cut {cut}"
            );
        }
    }
    Ok(())
}
