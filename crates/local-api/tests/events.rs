//! PlatformEvent ingress qua `POST /control/events` vào Engine thật: dedup, cửa sổ đáp án và
//! chấm điểm do Engine/Domain quyết định.
#[path = "events/reconnect.rs"]
mod reconnect;
#[path = "../../connector-core/tests/support/scripted_connector.rs"]
mod scripted_connector;
mod support;
use serde_json::{Value, json};
use support::*;

fn comment(event_id: &str, user: &str, text: &str) -> Value {
    json!({
        "schema_version": 1,
        "event_id": event_id,
        "platform": "simulator",
        "room_id": "sim-room-1",
        "event_type": "comment",
        "user": {"platform_user_id": user, "display_name": user},
        "content": {"text": text},
        "occurred_at": "2026-11-14T12:00:00.000Z",
        "local_received_at_monotonic_ms": 0
    })
}

async fn send(harness: &Harness, event: &Value) -> TestResult<(String, Value)> {
    harness
        .post_to(
            "/control/events",
            &harness.control,
            "application/json",
            &serde_json::to_vec(event)?,
        )
        .await
}

async fn outcome(harness: &Harness, event: &Value) -> TestResult<(String, String)> {
    let (status, body) = send(harness, event).await?;
    assert_eq!(status, "200", "{body}");
    Ok((
        body["status"].as_str().unwrap_or_default().to_owned(),
        body["code"].as_str().unwrap_or_default().to_owned(),
    ))
}

#[tokio::test]
async fn comments_are_deduplicated_windowed_and_scored_by_the_engine() -> TestResult {
    let directory = tempfile::tempdir()?;
    let harness = Harness::start(directory.path()).await?;
    assert_eq!(
        outcome(&harness, &comment("early", "viewer-1", "LIGHTER")).await?,
        ("rejected".into(), "no_active_session".into())
    );
    harness.command(start_session("session-1")).await?;
    harness
        .command(command(
            "round-1",
            "prepare_round",
            Some("session-1"),
            json!({}),
        ))
        .await?;
    let target = json!({"round_id": "round-1"});
    harness
        .command(command(
            "start-1",
            "start_round",
            Some("session-1"),
            target.clone(),
        ))
        .await?;
    // Countdown: comment chưa được tính là đáp án.
    let (status, _) = outcome(&harness, &comment("countdown", "viewer-1", "LIGHTER")).await?;
    assert_ne!(status, "accepted");
    harness.clock.advance(3_100);
    // Chờ worker poll mở cửa sổ đáp án.
    let mut opened = false;
    for attempt in 0..400 {
        let event = comment(&format!("probe-{attempt}"), "viewer-probe", "wrong");
        if outcome(&harness, &event).await? == ("accepted".into(), "answer_buffered".into()) {
            opened = true;
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    }
    assert!(opened, "answer window never opened");
    let correct = comment("answer-1", "viewer-1", "lighter");
    assert_eq!(
        outcome(&harness, &correct).await?,
        ("accepted".into(), "answer_buffered".into())
    );
    // Reconnect connector gửi lại cùng event_id: không chấm lần hai.
    assert_eq!(
        outcome(&harness, &correct).await?,
        ("duplicate".into(), "duplicate_event".into())
    );
    let mut other_room = comment("answer-2", "viewer-2", "LIGHTER");
    other_room["room_id"] = json!("another-room");
    assert_eq!(
        outcome(&harness, &other_room).await?,
        ("rejected".into(), "source_conflict".into())
    );
    let (status, _) = send(&harness, &json!({"event_id": "x"})).await?;
    assert_eq!(status, "200");
    assert_eq!(
        outcome(&harness, &json!({"event_id": "x"})).await?,
        ("rejected".into(), "invalid_event".into())
    );
    assert_eq!(
        harness
            .post_to(
                "/control/events",
                &harness.overlay,
                "application/json",
                b"{}"
            )
            .await?
            .0,
        "403"
    );

    harness
        .command(command("close-1", "close_round", Some("session-1"), target))
        .await?;
    let late = comment("late", "viewer-3", "LIGHTER");
    let (status, _) = outcome(&harness, &late).await?;
    assert_eq!(status, "rejected");
    harness.expire_announcement().await?;
    harness
        .until_accepted("complete", |id| {
            command(id, "complete_session", Some("session-1"), json!({}))
        })
        .await?;
    let engine = harness.shutdown().await?;
    let snapshot = engine.snapshot().ok_or("session")?;
    let winner = snapshot
        .leaderboard()
        .participants
        .iter()
        .find(|p| p.participant.key().user_id.as_str() == "viewer-1")
        .ok_or("viewer-1 registered")?;
    assert_eq!(winner.correct_answers_count.get(), 1);
    assert!(winner.total_score.get() > 0);
    let probe = snapshot
        .leaderboard()
        .participants
        .iter()
        .find(|p| p.participant.key().user_id.as_str() == "viewer-probe")
        .ok_or("probe registered")?;
    assert_eq!(probe.total_score.get(), 0);
    Ok(())
}
