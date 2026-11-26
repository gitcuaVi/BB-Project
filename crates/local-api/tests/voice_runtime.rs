//! 10.04b end-to-end: vòng chốt điểm → Voice Runtime tạo job/WAV → Overlay lấy artifact qua
//! `/voice/*` → ACK → Engine kết thúc voice sớm hơn timeout; `cancel_voice` dừng giữa chừng.
#[path = "voice_runtime/mute.rs"]
mod mute;
#[path = "voice_runtime/replay.rs"]
mod replay;
mod support;
use live_quiz_voice_runtime::{Announcement, SpeechSynthesizer, SynthesisError};
use serde_json::{Value, json};
use std::{sync::Arc, time::Duration};
use support::*;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
};

/// 10 ms im lặng: đủ để kiểm framing, không cần provider thật.
struct Silence;
impl SpeechSynthesizer for Silence {
    fn synthesize(&self, announcement: &Announcement) -> Result<Vec<i16>, SynthesisError> {
        assert!(
            announcement.text().starts_with("Đáp án đúng là "),
            "{}",
            announcement.text()
        );
        Ok(vec![0; 240])
    }
    fn is_ai_voice(&self) -> bool {
        true
    }
}

fn key(job: &str) -> String {
    use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
    URL_SAFE_NO_PAD.encode(job)
}

async fn get(harness: &Harness, path: &str) -> TestResult<(String, Vec<u8>)> {
    let mut stream = TcpStream::connect(harness.address).await?;
    stream
        .write_all(
            format!(
                "GET {path} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\nAuthorization: Bearer {}\r\n\r\n",
                harness.address, harness.overlay
            )
            .as_bytes(),
        )
        .await?;
    let mut raw = Vec::new();
    tokio::time::timeout(Duration::from_secs(5), stream.read_to_end(&mut raw)).await??;
    let split = raw
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .ok_or("header")?;
    let status = String::from_utf8(raw.get(9..12).ok_or("status")?.to_vec())?;
    Ok((status, raw.get(split + 4..).unwrap_or_default().to_vec()))
}

/// Chơi một vòng tới khi voice job ở trạng thái playing (artifact phục vụ được).
async fn round_until_voice(harness: &Harness, round: &str) -> TestResult<Value> {
    harness
        .command(command(
            round,
            "prepare_round",
            Some("session-1"),
            json!({}),
        ))
        .await?;
    let target = json!({"round_id": round});
    harness
        .command(command(
            &format!("start-{round}"),
            "start_round",
            Some("session-1"),
            target.clone(),
        ))
        .await?;
    harness.clock.advance(3_100);
    harness
        .until_accepted(&format!("close-{round}"), |id| {
            command(id, "close_round", Some("session-1"), target.clone())
        })
        .await?;
    let manifest_path = format!("/voice/{}/manifest", key(round));
    for _ in 0..400 {
        let (status, body) = get(harness, &manifest_path).await?;
        if status == "200" {
            return Ok(serde_json::from_slice(&body)?);
        }
        assert!(status == "404" || status == "409", "{status}");
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    Err("voice artifact never became ready".into())
}

fn ack(event: &str, job: &str, extra: Value) -> Value {
    let mut ack = json!({
        "schema_version": 1,
        "event_id": format!("{job}-{event}"),
        "event_type": event,
        "session_id": "session-1",
        "round_id": job,
        "voice_job_id": job,
        "client_id": "overlay-1",
        "occurred_at": "2026-11-14T12:00:00.000Z",
        "playback_elapsed_ms": 0
    });
    if let (Some(target), Some(extra)) = (ack.as_object_mut(), extra.as_object()) {
        target.extend(extra.clone());
    }
    ack
}

async fn post_ack(harness: &Harness, job: &str, body: &Value) -> TestResult<String> {
    let path = format!("/voice/{}/ack", key(job));
    let (status, _) = harness
        .post_to(
            &path,
            &harness.overlay,
            "application/json",
            &serde_json::to_vec(body)?,
        )
        .await?;
    Ok(status)
}

#[tokio::test]
async fn completed_ack_finishes_voice_before_timeout_and_cancel_stops_it() -> TestResult {
    let directory = tempfile::tempdir()?;
    let harness = Harness::start_with_voice(directory.path(), Arc::new(Silence)).await?;
    harness.command(start_session("session-1")).await?;

    let manifest = round_until_voice(&harness, "round-1").await?;
    assert_eq!(manifest["voice_job_id"], "round-1");
    assert_eq!(manifest["session_id"], "session-1");
    assert_eq!(manifest["byte_length"], 524);
    let (status, wav) = get(&harness, &format!("/voice/{}", key("round-1"))).await?;
    assert_eq!(status, "200");
    assert_eq!(wav.len(), 524);
    assert_eq!(wav.get(..4), Some(b"RIFF".as_slice()));

    assert_eq!(
        post_ack(
            &harness,
            "round-1",
            &ack("playback_started", "round-1", json!({}))
        )
        .await?,
        "204"
    );
    let completed = ack(
        "playback_completed",
        "round-1",
        json!({"playback_elapsed_ms": 10}),
    );
    assert_eq!(post_ack(&harness, "round-1", &completed).await?, "204");
    // Engine kết thúc announcing ngay, không cần đợi voice timeout 15 giây.
    let mut finished = false;
    for _ in 0..400 {
        if get(&harness, &format!("/voice/{}/manifest", key("round-1")))
            .await?
            .0
            == "410"
        {
            finished = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    assert!(finished, "voice job never finished");

    round_until_voice(&harness, "round-2").await?;
    let cancelled = harness
        .command(command(
            "cancel-2",
            "cancel_voice",
            Some("session-1"),
            json!({"round_id": "round-2"}),
        ))
        .await?;
    assert_eq!(cancelled["outcome"], "accepted", "{cancelled}");
    assert_eq!(
        cancelled["effect"]["resulting_state"],
        state("active", "showing_result")
    );
    assert_eq!(
        get(&harness, &format!("/voice/{}/manifest", key("round-2")))
            .await?
            .0,
        "410"
    );
    // ACK đến muộn sau cancel vẫn 204 nhưng không đổi gì; không cancel được lần hai.
    let late = ack(
        "playback_completed",
        "round-2",
        json!({"playback_elapsed_ms": 10}),
    );
    assert_eq!(post_ack(&harness, "round-2", &late).await?, "204");
    let again = harness
        .command(command(
            "cancel-2b",
            "cancel_voice",
            Some("session-1"),
            json!({"round_id": "round-2"}),
        ))
        .await?;
    assert_eq!(again["error"]["code"], "invalid_transition");
    let replay = harness
        .command(command(
            "replay-2",
            "replay_voice",
            Some("session-1"),
            json!({"round_id": "round-2"}),
        ))
        .await?;
    assert_eq!(replay["outcome"], "accepted", "{replay}");
    assert_eq!(
        replay["effect"]["resulting_state"],
        state("active", "announcing")
    );
    let cancelled_replay = harness
        .command(command(
            "cancel-replay-2",
            "cancel_voice",
            Some("session-1"),
            json!({"round_id": "round-2"}),
        ))
        .await?;
    assert_eq!(
        cancelled_replay["outcome"], "accepted",
        "{cancelled_replay}"
    );

    let completed_session = harness
        .command(command(
            "complete",
            "complete_session",
            Some("session-1"),
            json!({}),
        ))
        .await?;
    assert_eq!(
        completed_session["outcome"], "accepted",
        "{completed_session}"
    );
    harness.shutdown().await?;
    Ok(())
}

#[tokio::test]
async fn muted_fallback_fails_the_job_and_ends_announcing_without_waiting_for_timeout() -> TestResult
{
    use live_quiz_voice_runtime::{BreakerPolicy, ClipLibrary, FallbackSynthesizer};
    let directory = tempfile::tempdir()?;
    let fallback = Arc::new(FallbackSynthesizer::new(
        None,
        ClipLibrary::chimes(),
        BreakerPolicy::default(),
        Arc::new(|| 0),
    ));
    fallback.set_muted(true);
    let harness = Harness::start_with_voice(directory.path(), fallback.clone()).await?;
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
    harness
        .until_accepted("close", |id| {
            command(id, "close_round", Some("session-1"), target.clone())
        })
        .await?;
    // Không tiến clock: complete chỉ được chấp nhận khi Engine đã rời announcing nhờ job failed.
    harness
        .until_accepted("complete", |id| {
            command(id, "complete_session", Some("session-1"), json!({}))
        })
        .await?;
    assert_eq!(
        get(&harness, &format!("/voice/{}/manifest", key("round-1")))
            .await?
            .0,
        "410"
    );
    assert!(fallback.health().muted);
    harness.shutdown().await?;
    Ok(())
}
