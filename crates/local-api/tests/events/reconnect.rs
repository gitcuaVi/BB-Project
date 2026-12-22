use super::{Harness, TestResult, command, outcome, start_session};
use crate::scripted_connector::{ScriptedConnector, comment};
use live_quiz_connector_core::{
    ConnectorErrorCode, CursorCheckpoint, LiveReference, NormalizationContext, PlatformConnector,
    ReceiveStamp, UtcTimestamp, normalize_event,
};
use live_quiz_domain::{MonotonicMs, RoundId, repository::RoundResultRepository};
use serde_json::{json, to_value};

async fn deliver_comment(
    harness: &Harness,
    connector: &mut ScriptedConnector,
    checkpoint: &mut CursorCheckpoint,
) -> TestResult<(String, String)> {
    let mut batch = connector.next_batch().await?;
    assert_eq!(batch.events.len(), 1);
    let comment = batch.events.pop().ok_or("empty connector page")?;
    let normalized = normalize_event(
        NormalizationContext {
            platform: connector.platform(),
            capabilities: connector.capabilities(),
        },
        comment,
        ReceiveStamp {
            occurred_at: UtcTimestamp::parse("2026-11-14T12:00:00.000Z")?,
            local_received_at: MonotonicMs::new(0)?,
        },
    )?;
    checkpoint.stage(batch.cursor);
    outcome(harness, &to_value(normalized.event)?).await
}

#[tokio::test]
async fn connector_resume_replays_uncommitted_page_without_double_scoring() -> TestResult {
    let directory = tempfile::tempdir()?;
    let harness = Harness::start(directory.path()).await?;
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
    harness.clock.advance(3_100);

    let pages = vec![
        vec![comment("page-1", "viewer-1", "LIGHTER")],
        vec![comment("page-2", "viewer-2", "LIGHTER")],
        vec![comment("page-3", "viewer-3", "LIGHTER")],
    ];
    let mut connector = ScriptedConnector::new(pages, Some(2));
    let mut checkpoint = CursorCheckpoint::default();
    let live = LiveReference::new("room-1")?;
    connector.connect(&live, None).await?;
    let accepted = ("accepted".to_owned(), "answer_buffered".to_owned());
    assert_eq!(
        deliver_comment(&harness, &mut connector, &mut checkpoint).await?,
        accepted
    );
    checkpoint.commit();
    harness.clock.advance(100);
    assert_eq!(
        deliver_comment(&harness, &mut connector, &mut checkpoint).await?,
        accepted
    );

    // The second page reached SQLite before the transport failure, but its cursor did not commit.
    let Err(interruption) = connector.next_batch().await else {
        return Err("expected scripted transport failure".into());
    };
    assert_eq!(interruption.code, ConnectorErrorCode::StreamClosed);
    checkpoint.discard_staged();
    assert_eq!(
        checkpoint.resume_point().map(|cursor| cursor.as_str()),
        Some("1")
    );
    connector.connect(&live, checkpoint.resume_point()).await?;
    harness.clock.advance(100);
    assert_eq!(
        deliver_comment(&harness, &mut connector, &mut checkpoint).await?,
        ("duplicate".into(), "duplicate_event".into()),
    );
    checkpoint.commit();
    harness.clock.advance(100);
    assert_eq!(
        deliver_comment(&harness, &mut connector, &mut checkpoint).await?,
        accepted
    );
    checkpoint.commit();
    connector.disconnect().await;

    harness
        .command(command("close-1", "close_round", Some("session-1"), target))
        .await?;
    harness.expire_announcement().await?;
    harness
        .until_accepted("complete", |id| {
            command(id, "complete_session", Some("session-1"), json!({}))
        })
        .await?;
    let engine = harness.shutdown().await?;
    let snapshot = engine.snapshot().ok_or("session")?;
    let participants = &snapshot.leaderboard().participants;
    assert_eq!(participants.len(), 3);
    for participant in participants {
        assert_eq!(participant.correct_answers_count.get(), 1);
        assert!(participant.total_score.get() > 0);
    }
    let result = engine
        .into_store()
        .round_result(snapshot.session_id(), &RoundId::new("round-1")?)?
        .ok_or("persisted round result")?;
    let counts = result.counts();
    assert_eq!(counts.accepted_comment_count.get(), 3);
    assert_eq!(counts.correct_users_count.get(), 3);
    Ok(())
}
