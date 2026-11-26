use super::*;
use live_quiz_voice_runtime::{Announcement, SpeechSynthesizer, SynthesisError};
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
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
async fn emergency_mute_emits_terminal_voice_state_and_reconnect_never_receives_playing()
-> TestResult {
    let schemas = Schemas::load()?;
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
    let target = json!({"round_id":"round-1"});
    harness
        .command(command(
            "start-1",
            "start_round",
            Some("session-1"),
            target.clone(),
        ))
        .await?;
    harness.clock.advance(3100);
    harness
        .until_accepted("close", |id| {
            command(id, "close_round", Some("session-1"), target.clone())
        })
        .await?;
    let mut socket = connect(&harness, "/ws/overlay", &harness.overlay).await?;
    hello(&mut socket, None).await?;
    let initial = next(&mut socket, &schemas).await?;
    let mut result = initial["round"]["result"].clone();
    let mut last = initial["sequence_number"].as_u64().ok_or("sequence")?;
    let mut current = initial["voice"]["current_job"].clone();
    while current["status"] != "playing" {
        let delta = next(&mut socket, &schemas).await?;
        last += 1;
        assert_eq!(delta["sequence_number"], last);
        if delta["delta_type"] == "round_updated" {
            result = delta["payload"]["round"]["result"].clone();
        }
        if delta["delta_type"] == "voice_updated" {
            current = delta["payload"]["voice"]["current_job"].clone();
        }
    }
    let mut connection = tokio::net::TcpStream::connect(harness.address).await?;
    assert!(!result.is_null(), "result must be visible before playing");
    connection.write_all(format!("GET /control/voice-mute HTTP/1.1\r\nHost: {}\r\nAuthorization: Bearer {}\r\nConnection: close\r\n\r\n",harness.address,harness.control).as_bytes()).await?;
    let mut response = Vec::new();
    tokio::time::timeout(
        Duration::from_secs(5),
        connection.read_to_end(&mut response),
    )
    .await??;
    let split = response
        .windows(4)
        .position(|bytes| bytes == b"\r\n\r\n")
        .ok_or("header")?;
    let mute: Value = serde_json::from_slice(&response[split + 4..])?;
    let setting = json!({"schema_version":1,"command_id":"mute-ws","runtime_id":mute["runtime_id"],"expected_revision":mute["revision"],"is_muted":true});
    let (status, accepted) = harness
        .post_to(
            "/control/voice-mute",
            &harness.control,
            "application/json",
            &serde_json::to_vec(&setting)?,
        )
        .await?;
    assert_eq!(status, "200");
    assert_eq!(accepted["outcome"], "accepted");
    until_round_state(&mut socket, &schemas, &mut last, "showing_result").await?;
    loop {
        let delta = next(&mut socket, &schemas).await?;
        last += 1;
        assert_eq!(delta["sequence_number"], last);
        if delta["delta_type"] == "voice_updated" {
            assert_eq!(
                delta["payload"]["voice"]["current_job"]["status"],
                "cancelled"
            );
            break;
        }
    }
    let mut reconnected = connect(&harness, "/ws/overlay", &harness.overlay).await?;
    hello(&mut reconnected, None).await?;
    let snapshot = next(&mut reconnected, &schemas).await?;
    assert_eq!(snapshot["voice"]["current_job"]["status"], "cancelled");
    assert_eq!(snapshot["round"]["result"], result);
    drop(socket);
    drop(reconnected);
    harness.shutdown().await?;
    Ok(())
}
