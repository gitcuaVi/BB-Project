//! Simulator → Local API → Engine thật (SQLite): burst ≥ 1.000 comment, đếm kết quả và kiểm
//! Engine chấm người đúng. Dùng chung harness với integration test của Local API.
#[path = "end_to_end/load.rs"]
mod load;
#[path = "end_to_end/studio.rs"]
mod studio;
#[path = "../../../crates/local-api/tests/support/mod.rs"]
mod support;
use live_quiz_event_simulator::*;
use live_quiz_game_engine::SessionEngine;
use live_quiz_persistence_sqlite::LocalDatabase;
use serde_json::json;
use std::collections::HashSet;
use support::*;

async fn start_answer_window(harness: &Harness) -> TestResult {
    harness.command(start_session("session-1")).await?;
    harness
        .command(command(
            "round-1",
            "prepare_round",
            Some("session-1"),
            json!({}),
        ))
        .await?;
    harness
        .command(command(
            "start-1",
            "start_round",
            Some("session-1"),
            json!({"round_id": "round-1"}),
        ))
        .await?;
    harness.clock.advance(3_100);
    Ok(())
}

async fn finish_session(harness: Harness) -> TestResult<SessionEngine<LocalDatabase>> {
    harness
        .command(command(
            "close-1",
            "close_round",
            Some("session-1"),
            json!({"round_id": "round-1"}),
        ))
        .await?;
    harness.expire_announcement().await?;
    harness
        .until_accepted("complete", |id| {
            command(id, "complete_session", Some("session-1"), json!({}))
        })
        .await?;
    harness.shutdown().await
}

fn burst_scenario() -> TestResult<Scenario> {
    Ok(serde_json::from_value(json!({
        "seed": 2026,
        "users": 300,
        "comments": 200,
        "duration_ms": 1000,
        "correct_answers": ["LIGHTER"],
        "wrong_answers": ["MATCH", "FIRE", "CANDLE"],
        "correct_permille": 300,
        "spam_permille": 100,
        "duplicate_permille": 50,
        "burst": {"comments": 1000, "window_ms": 200}
    }))?)
}

#[tokio::test]
async fn seeded_burst_is_ingested_deduplicated_and_scored() -> TestResult {
    let directory = tempfile::tempdir()?;
    let harness = Harness::start(directory.path()).await?;
    let sink = HttpSink::new(
        &format!("http://{}", harness.address),
        harness.control.clone(),
    )?;
    start_answer_window(&harness).await?;
    // Chờ worker mở cửa sổ đáp án; probe là comment sai từ user riêng.
    let mut opened = false;
    for attempt in 0..400 {
        let mut probe = generate(&burst_scenario()?)?.remove(0).event;
        probe["event_id"] = json!(format!("probe-{attempt}"));
        probe["user"]["platform_user_id"] = json!("probe-user");
        probe["content"]["text"] = json!("probe");
        if sink.send(&probe).await?.code.as_deref() == Some("answer_buffered") {
            opened = true;
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    }
    assert!(opened, "answer window never opened");

    let timeline = generate(&burst_scenario()?)?;
    assert_eq!(timeline.len(), 1200);
    let mut seen = HashSet::new();
    let duplicates = timeline
        .iter()
        .filter(|timed| !seen.insert(timed.event["event_id"].to_string()))
        .count() as u64;
    assert!(duplicates > 0);
    let (_controls, receiver) = tokio::sync::mpsc::channel(1);
    let player = Player::new(timeline, 1000).map_err(|_| "speed")?;
    let summary = play(player, &sink, Pacing::AsFastAsPossible, receiver).await?;
    assert_eq!(summary.sent, 1200, "{}", summary.render());
    assert_eq!(
        summary.count("duplicate"),
        duplicates,
        "{}",
        summary.render()
    );
    assert_eq!(
        summary.code_count("duplicate", "duplicate_event"),
        duplicates
    );
    assert_eq!(
        summary.count("accepted"),
        1200 - duplicates,
        "{}",
        summary.render()
    );
    assert_eq!(summary.count("rejected"), 0, "{}", summary.render());
    assert_eq!(summary.count("backpressure"), 0);

    let engine = finish_session(harness).await?;
    let snapshot = engine.snapshot().ok_or("session")?;
    let participants = &snapshot.leaderboard().participants;
    let scored: Vec<_> = participants
        .iter()
        .filter(|p| p.total_score.get() > 0)
        .collect();
    // Một câu một vòng: chỉ người đúng mới có điểm, mỗi người tối đa một câu đúng.
    assert!(!scored.is_empty());
    assert!(scored.iter().all(|p| p.correct_answers_count.get() == 1));
    assert!(participants.len() > 200, "{}", participants.len());
    Ok(())
}
