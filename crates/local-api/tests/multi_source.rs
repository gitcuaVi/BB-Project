//! Several platforms feed one session (ADR 0055): one round, one winner chosen by the Engine's own
//! receive order, participants kept apart per platform, and one live room per platform.
mod support;
use live_quiz_domain::{Platform, RoundId, SessionId};
use serde_json::{Value, json};
use std::time::Duration;
use support::*;

fn comment(platform: &str, room: &str, event_id: &str, user: &str, text: &str) -> Value {
    json!({
        "schema_version": 1,
        "event_id": event_id,
        "platform": platform,
        "room_id": room,
        "event_type": "comment",
        "user": {"platform_user_id": user, "display_name": user},
        "content": {"text": text},
        "occurred_at": "2026-11-14T12:00:00.000Z",
        "local_received_at_monotonic_ms": 0
    })
}

async fn outcome(harness: &Harness, event: &Value) -> TestResult<(String, String)> {
    let (status, body) = harness
        .post_to(
            "/control/events",
            &harness.control,
            "application/json",
            &serde_json::to_vec(event)?,
        )
        .await?;
    assert_eq!(status, "200", "{body}");
    Ok((
        body["status"].as_str().unwrap_or_default().to_owned(),
        body["code"].as_str().unwrap_or_default().to_owned(),
    ))
}

fn answered() -> (String, String) {
    ("accepted".to_owned(), "answer_buffered".to_owned())
}

async fn open_the_answer_window(harness: &Harness) -> TestResult {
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
    for attempt in 0..400 {
        let probe = comment(
            "youtube",
            "yt-room",
            &format!("probe-{attempt}"),
            "probe",
            "x",
        );
        if outcome(harness, &probe).await? == answered() {
            return Ok(());
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    Err("the answer window never opened".into())
}

#[tokio::test]
async fn platforms_share_one_round_and_the_first_correct_answer_by_arrival_wins() -> TestResult {
    let directory = tempfile::tempdir()?;
    let harness = Harness::start(directory.path()).await?;
    open_the_answer_window(&harness).await?;

    // The same viewer id and the same event id exist on two platforms. Those are different
    // people and different events.
    let youtube = comment("youtube", "yt-room", "e-1", "u-1", "lighter");
    let tiktok = comment("tiktok", "tt-room", "e-1", "u-1", "lighter");
    assert_eq!(outcome(&harness, &youtube).await?, answered());
    harness.clock.advance(400);
    assert_eq!(outcome(&harness, &tiktok).await?, answered());
    // A repeat on the same platform is a duplicate; the other platform's copy was not.
    assert_eq!(
        outcome(&harness, &tiktok).await?,
        ("duplicate".into(), "duplicate_event".into())
    );
    // A third source with its own room, and a wrong answer.
    let simulator = comment("simulator", "sim-room", "e-2", "u-2", "wrong");
    assert_eq!(outcome(&harness, &simulator).await?, answered());

    harness
        .command(command(
            "close-1",
            "close_round",
            Some("session-1"),
            json!({"round_id": "round-1"}),
        ))
        .await?;
    let controls = harness.native_session();
    let result = loop {
        let view = controls
            .round(SessionId::new("session-1")?, RoundId::new("round-1")?)
            .await?;
        if let Some(result) = view.result {
            break result;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    };
    let winner = result
        .winner()
        .ok_or("a correct answer must produce a winner")?;
    let key = winner.participant().key();
    assert_eq!(key.platform, Platform::Youtube, "YouTube arrived first");
    assert_eq!(key.user_id.as_str(), "u-1");
    assert_eq!(result.counts().correct_users_count.get(), 2);

    let engine = harness.shutdown().await?;
    let snapshot = engine.snapshot().ok_or("session")?;
    let rows = &snapshot.leaderboard().participants;
    let find = |platform: Platform, user: &str| {
        rows.iter().find(|row| {
            let key = row.participant.key();
            key.platform == platform && key.user_id.as_str() == user
        })
    };
    let on_youtube = find(Platform::Youtube, "u-1").ok_or("youtube u-1")?;
    let on_tiktok = find(Platform::Tiktok, "u-1").ok_or("tiktok u-1")?;
    assert_eq!(on_youtube.correct_answers_count.get(), 1);
    assert_eq!(on_tiktok.correct_answers_count.get(), 1);
    assert!(
        on_youtube.total_score.get() >= on_tiktok.total_score.get(),
        "the earlier answer never scores less"
    );
    assert_eq!(
        find(Platform::Simulator, "u-2")
            .ok_or("simulator u-2")?
            .correct_answers_count
            .get(),
        0
    );
    Ok(())
}

#[tokio::test]
async fn a_platform_has_one_room_per_session_and_other_platforms_are_unaffected() -> TestResult {
    let directory = tempfile::tempdir()?;
    let harness = Harness::start(directory.path()).await?;
    open_the_answer_window(&harness).await?;

    let tiktok = comment("tiktok", "tt-room", "t-1", "u-3", "lighter");
    assert_eq!(outcome(&harness, &tiktok).await?, answered());
    let other_tiktok_room = comment("tiktok", "tt-other", "t-2", "u-4", "lighter");
    assert_eq!(
        outcome(&harness, &other_tiktok_room).await?,
        ("rejected".into(), "source_conflict".into())
    );
    let other_youtube_room = comment("youtube", "yt-other", "y-2", "u-4", "lighter");
    assert_eq!(
        outcome(&harness, &other_youtube_room).await?,
        ("rejected".into(), "source_conflict".into())
    );
    // The original rooms keep working after the conflicts.
    let youtube = comment("youtube", "yt-room", "y-3", "u-5", "lighter");
    assert_eq!(outcome(&harness, &youtube).await?, answered());
    harness.shutdown().await?;
    Ok(())
}

#[tokio::test]
async fn one_platform_bursting_does_not_stop_the_others_from_being_scored() -> TestResult {
    let directory = tempfile::tempdir()?;
    let harness = Harness::start(directory.path()).await?;
    open_the_answer_window(&harness).await?;

    for index in 0..300 {
        let event = comment(
            "tiktok",
            "tt-room",
            &format!("burst-{index}"),
            &format!("b-{index}"),
            "wrong",
        );
        assert_eq!(outcome(&harness, &event).await?.0, "accepted");
    }
    let youtube = comment("youtube", "yt-room", "y-late", "late-viewer", "lighter");
    assert_eq!(outcome(&harness, &youtube).await?, answered());
    harness.shutdown().await?;
    Ok(())
}
