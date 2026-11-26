use super::*;

async fn ready(harness: &Harness, job: &str) -> TestResult<Value> {
    for _ in 0..400 {
        let (status, body) = get(harness, &format!("/voice/{}/manifest", key(job))).await?;
        if status == "200" {
            return Ok(serde_json::from_slice(&body)?);
        }
        assert!(status == "404" || status == "409", "{job}: {status}");
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    Err("replay artifact never ready".into())
}
async fn finish(harness: &Harness, round: &str, job: &str) -> TestResult {
    for event in ["playback_started", "playback_completed"] {
        let mut observation = ack(event, job, json!({}));
        observation["round_id"] = json!(round);
        assert_eq!(post_ack(harness, job, &observation).await?, "204");
    }
    for _ in 0..400 {
        if get(harness, &format!("/voice/{}/manifest", key(job)))
            .await?
            .0
            == "410"
        {
            return Ok(());
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    Err("voice did not finish".into())
}
fn replay_command(id: &str) -> Value {
    command(
        id,
        "replay_voice",
        Some("session-1"),
        json!({"round_id": "round-1"}),
    )
}

#[tokio::test]
async fn replay_manifest_ack_stale_job_cancel_and_duplicate_are_scoped_to_the_new_job() -> TestResult
{
    let directory = tempfile::tempdir()?;
    let harness = Harness::start_with_voice(directory.path(), Arc::new(Silence)).await?;
    harness.command(start_session("session-1")).await?;
    round_until_voice(&harness, "round-1").await?;
    finish(&harness, "round-1", "round-1").await?;
    let response = harness.command(replay_command("replay-1")).await?;
    assert_eq!(response["outcome"], "accepted", "{response}");
    let manifest = ready(&harness, "replay-1").await?;
    assert_eq!(manifest["voice_job_id"], "replay-1");
    assert_eq!(manifest["round_id"], "round-1");
    let duplicate = harness.command(replay_command("replay-1")).await?;
    assert_eq!(duplicate["outcome"], "duplicate");
    let busy = harness.command(replay_command("replay-busy")).await?;
    assert_eq!(busy["error"]["code"], "invalid_transition");
    let stale = ack("playback_completed", "round-1", json!({}));
    assert_eq!(post_ack(&harness, "round-1", &stale).await?, "204");
    assert_eq!(
        get(&harness, &format!("/voice/{}/manifest", key("replay-1")))
            .await?
            .0,
        "200"
    );
    finish(&harness, "round-1", "replay-1").await?;
    let replay2 = harness.command(replay_command("replay-2")).await?;
    assert_eq!(replay2["outcome"], "accepted", "{replay2}");
    ready(&harness, "replay-2").await?;
    let cancel = harness
        .command(command(
            "cancel-replay",
            "cancel_voice",
            Some("session-1"),
            json!({"round_id": "round-1"}),
        ))
        .await?;
    assert_eq!(cancel["outcome"], "accepted", "{cancel}");
    assert_eq!(
        get(&harness, &format!("/voice/{}/manifest", key("replay-2")))
            .await?
            .0,
        "410"
    );
    let completed = harness
        .command(command(
            "complete",
            "complete_session",
            Some("session-1"),
            json!({}),
        ))
        .await?;
    assert_eq!(completed["outcome"], "accepted", "{completed}");
    harness.shutdown().await?;
    Ok(())
}

#[tokio::test]
async fn replay_receipt_survives_restart_without_provider_and_does_not_restart_audio() -> TestResult
{
    let directory = tempfile::tempdir()?;
    let harness = Harness::start_with_voice(directory.path(), Arc::new(Silence)).await?;
    harness.command(start_session("session-1")).await?;
    round_until_voice(&harness, "round-1").await?;
    finish(&harness, "round-1", "round-1").await?;
    let accepted = harness.command(replay_command("replay-1")).await?;
    assert_eq!(accepted["outcome"], "accepted", "{accepted}");
    ready(&harness, "replay-1").await?;
    drop(harness.shutdown().await?);
    let connection = rusqlite::Connection::open(directory.path().join("local.sqlite"))?;
    let audit: i64 =
        connection.query_row("SELECT COUNT(*) FROM round_audit", [], |row| row.get(0))?;
    let harness = Harness::start(directory.path()).await?;
    let duplicate = harness.command(replay_command("replay-1")).await?;
    assert_eq!(duplicate["outcome"], "duplicate", "{duplicate}");
    assert_eq!(duplicate["effect"], accepted["effect"]);
    let unavailable = harness.command(replay_command("new-replay")).await?;
    assert_eq!(unavailable["error"]["code"], "voice_unavailable");
    let after: i64 =
        connection.query_row("SELECT COUNT(*) FROM round_audit", [], |row| row.get(0))?;
    assert_eq!(after, audit);
    let recovered = harness.shutdown().await?;
    assert!(recovered.needs_round_recovery());
    Ok(())
}

#[tokio::test]
async fn explicit_replay_after_restart_uses_the_new_workers_clock_epoch() -> TestResult {
    let directory = tempfile::tempdir()?;
    let harness = Harness::start_with_voice(directory.path(), Arc::new(Silence)).await?;
    harness.command(start_session("session-1")).await?;
    round_until_voice(&harness, "round-1").await?;
    finish(&harness, "round-1", "round-1").await?;
    drop(harness.shutdown().await?);
    let harness = Harness::start_with_voice(directory.path(), Arc::new(Silence)).await?;
    let accepted = harness.command(replay_command("replay-new-epoch")).await?;
    assert_eq!(accepted["outcome"], "accepted", "{accepted}");
    ready(&harness, "replay-new-epoch").await?;
    finish(&harness, "round-1", "replay-new-epoch").await?;
    harness.shutdown().await?;
    Ok(())
}
