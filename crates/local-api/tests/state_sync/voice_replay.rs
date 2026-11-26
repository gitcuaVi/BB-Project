use super::*;
use live_quiz_voice_runtime::{Announcement, SpeechSynthesizer, SynthesisError};
use std::sync::Arc;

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
async fn replay_stream_has_new_job_same_round_result_and_contiguous_schema_valid_deltas()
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
    let target = json!({"round_id": "round-1"});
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
        .until_accepted("close-1", |id| {
            command(id, "close_round", Some("session-1"), target.clone())
        })
        .await?;
    harness
        .until_accepted("cancel-original", |id| {
            command(id, "cancel_voice", Some("session-1"), target.clone())
        })
        .await?;
    let mut socket = connect(&harness, "/ws/overlay", &harness.overlay).await?;
    hello(&mut socket, None).await?;
    let initial = next(&mut socket, &schemas).await?;
    let result = initial["round"]["result"].clone();
    let board = initial["leaderboard"].clone();
    let mut last = initial["sequence_number"].as_u64().ok_or("sequence")?;
    let accepted = harness
        .command(command(
            "replay-1",
            "replay_voice",
            Some("session-1"),
            target,
        ))
        .await?;
    assert_eq!(accepted["outcome"], "accepted", "{accepted}");
    let announcements = until_round_state(&mut socket, &schemas, &mut last, "announcing").await?;
    let round = &announcements.last().ok_or("announcing")?["payload"]["round"];
    assert_eq!(round["round_id"], "round-1");
    assert_eq!(round["result"], result);
    loop {
        let delta = next(&mut socket, &schemas).await?;
        last += 1;
        assert_eq!(delta["sequence_number"], last);
        if delta["delta_type"] == "voice_updated"
            && delta["payload"]["voice"]["current_job"]["status"] == "playing"
        {
            assert_eq!(
                delta["payload"]["voice"]["current_job"]["voice_job_id"],
                "replay-1"
            );
            assert_eq!(
                delta["payload"]["voice"]["current_job"]["round_id"],
                "round-1"
            );
            break;
        }
    }
    // Reconnect receives the current playback identity, never a second queued job.
    let mut reconnected = connect(&harness, "/ws/overlay", &harness.overlay).await?;
    hello(&mut reconnected, None).await?;
    let snapshot = next(&mut reconnected, &schemas).await?;
    assert_eq!(snapshot["voice"]["current_job"]["voice_job_id"], "replay-1");
    assert_eq!(snapshot["round"]["result"], result);
    assert_eq!(snapshot["leaderboard"], board);
    harness.clock.advance(15000);
    until_round_state(&mut socket, &schemas, &mut last, "showing_result").await?;
    drop(socket);
    drop(reconnected);
    harness.shutdown().await?;
    Ok(())
}
