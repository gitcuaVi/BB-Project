//! 03.06/05.03: accepted cancel receipts survive worker and SQLite reopen.
mod support;
use live_quiz_voice_runtime::{Announcement, SpeechSynthesizer, SynthesisError};
use serde_json::json;
use std::sync::Arc;
use support::*;

struct Silence;
impl SpeechSynthesizer for Silence {
    fn synthesize(&self, _: &Announcement) -> Result<Vec<i16>, SynthesisError> {
        Ok(vec![0; 240])
    }
    fn is_ai_voice(&self) -> bool {
        true
    }
}

#[tokio::test]
async fn cancelled_voice_retries_after_restart_without_provider_or_extra_transition() -> TestResult
{
    let directory = tempfile::tempdir()?;
    let harness = Harness::start_with_voice(directory.path(), Arc::new(Silence)).await?;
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
            "start",
            "start_round",
            Some("session-1"),
            target.clone(),
        ))
        .await?;
    harness.clock.advance(3_100);
    harness
        .until_accepted("close", |id| {
            command(id, "close_round", Some("session-1"), target.clone())
        })
        .await?;
    let cancelled = harness
        .until_accepted("cancel", |id| {
            command(id, "cancel_voice", Some("session-1"), target.clone())
        })
        .await?;
    let cancel_id = cancelled["command_id"]
        .as_str()
        .ok_or("cancel id")?
        .to_owned();
    let effect = cancelled["effect"].clone();
    drop(harness.shutdown().await?);
    let connection = rusqlite::Connection::open(directory.path().join("local.sqlite"))?;
    let audit_before: i64 =
        connection.query_row("SELECT COUNT(*) FROM round_audit", [], |row| row.get(0))?;
    let harness = Harness::start(directory.path()).await?;
    let retried = harness
        .command(command(
            &cancel_id,
            "cancel_voice",
            Some("session-1"),
            target,
        ))
        .await?;
    assert_eq!(retried["outcome"], "duplicate", "{retried}");
    assert_eq!(retried["original_outcome"], "accepted");
    assert_eq!(retried["effect"], effect);
    let audit_after: i64 =
        connection.query_row("SELECT COUNT(*) FROM round_audit", [], |row| row.get(0))?;
    assert_eq!(audit_after, audit_before);
    let conflict = harness
        .command(command(
            &cancel_id,
            "cancel_voice",
            Some("session-1"),
            json!({"round_id": "other-round"}),
        ))
        .await?;
    assert_eq!(conflict["error"]["code"], "command_id_conflict");
    // A receipt for an earlier round must never cancel the next round's voice.
    harness
        .command(command(
            "round-2",
            "prepare_round",
            Some("session-1"),
            json!({}),
        ))
        .await?;
    let next = json!({"round_id": "round-2"});
    harness
        .command(command(
            "start-2",
            "start_round",
            Some("session-1"),
            next.clone(),
        ))
        .await?;
    harness.clock.advance(3_100);
    harness
        .until_accepted("close-2", |id| {
            command(id, "close_round", Some("session-1"), next.clone())
        })
        .await?;
    let replay = harness
        .command(command(
            &cancel_id,
            "cancel_voice",
            Some("session-1"),
            json!({"round_id": "round-1"}),
        ))
        .await?;
    assert_eq!(replay["outcome"], "duplicate");
    harness
        .until_accepted("cancel-2", |id| {
            command(id, "cancel_voice", Some("session-1"), next.clone())
        })
        .await?;
    harness.shutdown().await?;
    Ok(())
}
