use super::*;
use std::sync::{Condvar, Mutex, PoisonError};

async fn control_state(harness: &Harness, bearer: &str) -> TestResult<(String, Value)> {
    let mut stream = TcpStream::connect(harness.address).await?;
    stream.write_all(format!("GET /control/voice-mute HTTP/1.1\r\nHost: {}\r\nConnection: close\r\nAuthorization: Bearer {bearer}\r\n\r\n", harness.address).as_bytes()).await?;
    let mut bytes = Vec::new();
    tokio::time::timeout(Duration::from_secs(5), stream.read_to_end(&mut bytes)).await??;
    let split = bytes
        .windows(4)
        .position(|part| part == b"\r\n\r\n")
        .ok_or("headers")?;
    let status = String::from_utf8(bytes.get(9..12).ok_or("status")?.to_vec())?;
    if status != "200" {
        return Ok((status, Value::Null));
    }
    let headers = String::from_utf8(bytes[..split].to_vec())?.to_lowercase();
    assert!(headers.contains("cache-control: no-store"));
    let state = serde_json::from_slice(&bytes[split + 4..])?;
    validate("voice-mute-state", &state)?;
    Ok((status, state))
}
fn validate(name: &str, value: &Value) -> TestResult {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../contracts/json-schema");
    let mut registry = jsonschema::Registry::new();
    for directory in [root.join("shared"), root.clone()] {
        for entry in std::fs::read_dir(directory)? {
            let path = entry?.path();
            if path
                .extension()
                .is_some_and(|extension| extension == "json")
            {
                let document: Value = serde_json::from_slice(&std::fs::read(path)?)?;
                let id = document["$id"].as_str().ok_or("schema id")?.to_owned();
                registry = registry.add(id, document)?;
            }
        }
    }
    let schema: Value =
        serde_json::from_slice(&std::fs::read(root.join(format!("{name}.v1.schema.json")))?)?;
    let validator = jsonschema::options()
        .with_registry(&registry.prepare()?)
        .build(&schema)?;
    assert!(validator.is_valid(value), "{name}: {value}");
    Ok(())
}
fn setting(id: &str, state: &Value, muted: bool) -> Value {
    json!({"schema_version":1,"command_id":id,"runtime_id":state["runtime_id"],"expected_revision":state["revision"],"is_muted":muted})
}
async fn submit(harness: &Harness, command: &Value) -> TestResult<Value> {
    let (status, response) = harness
        .post_to(
            "/control/voice-mute",
            &harness.control,
            "application/json",
            &serde_json::to_vec(command)?,
        )
        .await?;
    assert_eq!(status, "200", "{response}");
    validate("voice-mute-result", &response)?;
    Ok(response)
}
async fn play_to_generating(harness: &Harness) -> TestResult {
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
            "start",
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
    Ok(())
}
async fn ready(harness: &Harness, job: &str) -> TestResult<Value> {
    for _ in 0..400 {
        let (status, body) = get(harness, &format!("/voice/{}/manifest", key(job))).await?;
        if status == "200" {
            return Ok(serde_json::from_slice(&body)?);
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    Err("audio never ready".into())
}

#[tokio::test]
async fn mute_stops_playing_even_on_store_error_skips_next_round_and_unmute_needs_new_replay()
-> TestResult {
    let directory = tempfile::tempdir()?;
    let harness = Harness::start_with_voice(directory.path(), Arc::new(Silence)).await?;
    harness.command(start_session("session-1")).await?;
    round_until_voice(&harness, "round-1").await?;
    let state = control_state(&harness, &harness.control).await?.1;
    let connection = rusqlite::Connection::open(directory.path().join("local.sqlite"))?;
    connection.execute_batch("CREATE TRIGGER fail_mute BEFORE UPDATE ON voice_jobs BEGIN SELECT RAISE(ABORT,'injected'); END;")?;
    let muted = submit(&harness, &setting("mute", &state, true)).await?;
    assert_eq!(muted["outcome"], "accepted");
    assert_eq!(muted["state"]["is_muted"], true);
    assert_eq!(
        get(&harness, &format!("/voice/{}/manifest", key("round-1")))
            .await?
            .0,
        "410"
    );
    let pending = harness
        .command(command(
            "pending-complete",
            "complete_session",
            Some("session-1"),
            json!({}),
        ))
        .await?;
    assert_eq!(pending["error"]["code"], "invalid_transition");
    connection.execute_batch("DROP TRIGGER fail_mute")?;
    harness
        .until_accepted("next-round", |id| {
            command(id, "prepare_round", Some("session-1"), json!({}))
        })
        .await?;
    // Use the accepted prepare command ID, which is also the round ID.
    let round: String = connection.query_row(
        "SELECT round_id FROM rounds ORDER BY round_number DESC LIMIT 1",
        [],
        |row| row.get(0),
    )?;
    let target = json!({"round_id":round});
    harness
        .command(command(
            "start-2",
            "start_round",
            Some("session-1"),
            target.clone(),
        ))
        .await?;
    harness.clock.advance(3100);
    harness
        .until_accepted("close-2", |id| {
            command(id, "close_round", Some("session-1"), target.clone())
        })
        .await?;
    harness
        .until_accepted("pause", |id| {
            command(id, "pause_session", Some("session-1"), json!({}))
        })
        .await?;
    assert_ne!(
        get(&harness, &format!("/voice/{}/manifest", key(&round)))
            .await?
            .0,
        "200"
    );
    let denied = harness
        .command(command(
            "replay-muted",
            "replay_voice",
            Some("session-1"),
            target.clone(),
        ))
        .await?;
    assert_eq!(denied["error"]["code"], "voice_unavailable");
    let unmuted = submit(&harness, &setting("unmute", &muted["state"], false)).await?;
    assert_eq!(unmuted["state"]["is_muted"], false);
    assert_ne!(
        get(&harness, &format!("/voice/{}/manifest", key(&round)))
            .await?
            .0,
        "200"
    );
    harness
        .command(command(
            "resume",
            "resume_session",
            Some("session-1"),
            json!({}),
        ))
        .await?;
    let replay = harness
        .command(command(
            "replay-after-unmute",
            "replay_voice",
            Some("session-1"),
            target.clone(),
        ))
        .await?;
    assert_eq!(replay["outcome"], "accepted", "{replay}");
    ready(&harness, "replay-after-unmute").await?;
    submit(&harness, &setting("mute-replay", &unmuted["state"], true)).await?;
    let duplicate = harness
        .command(command(
            "replay-after-unmute",
            "replay_voice",
            Some("session-1"),
            target,
        ))
        .await?;
    assert_eq!(duplicate["outcome"], "duplicate", "{duplicate}");
    assert_eq!(
        get(
            &harness,
            &format!("/voice/{}/manifest", key("replay-after-unmute"))
        )
        .await?
        .0,
        "410"
    );
    harness.shutdown().await?;
    Ok(())
}

struct Stalled {
    started: std::sync::mpsc::SyncSender<()>,
    gate: Arc<(Mutex<bool>, Condvar)>,
}
impl SpeechSynthesizer for Stalled {
    fn synthesize(&self, _: &Announcement) -> Result<Vec<i16>, SynthesisError> {
        let _ = self.started.try_send(());
        let locked = self.gate.0.lock().unwrap_or_else(PoisonError::into_inner);
        let _released = self
            .gate
            .1
            .wait_while(locked, |released| !*released)
            .unwrap_or_else(PoisonError::into_inner);
        Ok(vec![0; 240])
    }
    fn is_ai_voice(&self) -> bool {
        true
    }
}
struct Release(Arc<(Mutex<bool>, Condvar)>);
impl Drop for Release {
    fn drop(&mut self) {
        *self.0.0.lock().unwrap_or_else(PoisonError::into_inner) = true;
        self.0.1.notify_all();
    }
}

#[tokio::test]
async fn muted_generation_and_late_provider_completion_cannot_revive_the_cancelled_job()
-> TestResult {
    let directory = tempfile::tempdir()?;
    let gate = Arc::new((Mutex::new(false), Condvar::new()));
    let release = Release(gate.clone());
    let (started, entered) = std::sync::mpsc::sync_channel(2);
    let harness =
        Harness::start_with_voice(directory.path(), Arc::new(Stalled { started, gate })).await?;
    play_to_generating(&harness).await?;
    entered.recv_timeout(Duration::from_secs(2))?;
    let state = control_state(&harness, &harness.control).await?.1;
    let muted = submit(&harness, &setting("mute-generating", &state, true)).await?;
    assert_eq!(
        get(&harness, &format!("/voice/{}/manifest", key("round-1")))
            .await?
            .0,
        "410"
    );
    let unmuted = submit(
        &harness,
        &setting("unmute-generating", &muted["state"], false),
    )
    .await?;
    assert_eq!(unmuted["outcome"], "accepted");
    let replay = harness
        .command(command(
            "fresh-replay",
            "replay_voice",
            Some("session-1"),
            json!({"round_id":"round-1"}),
        ))
        .await?;
    assert_eq!(replay["outcome"], "accepted", "{replay}");
    drop(release);
    ready(&harness, "fresh-replay").await?;
    assert_eq!(
        get(&harness, &format!("/voice/{}/manifest", key("round-1")))
            .await?
            .0,
        "410"
    );
    assert_eq!(
        post_ack(
            &harness,
            "round-1",
            &ack("playback_completed", "round-1", json!({}))
        )
        .await?,
        "204"
    );
    assert_eq!(
        get(
            &harness,
            &format!("/voice/{}/manifest", key("fresh-replay"))
        )
        .await?
        .0,
        "200"
    );
    harness.shutdown().await?;
    Ok(())
}

#[tokio::test]
async fn mute_authorization_validation_receipts_and_runtime_restart_are_scoped() -> TestResult {
    let directory = tempfile::tempdir()?;
    let harness = Harness::start(directory.path()).await?;
    assert_eq!(control_state(&harness, "").await?.0, "401");
    assert_eq!(control_state(&harness, &harness.overlay).await?.0, "403");
    let initial = control_state(&harness, &harness.control).await?.1;
    let mute = setting("mute-auth", &initial, true);
    for (bearer, mime, body, expected) in [
        (
            harness.overlay.as_str(),
            "application/json",
            serde_json::to_vec(&mute)?,
            "403",
        ),
        (
            harness.control.as_str(),
            "text/plain",
            serde_json::to_vec(&mute)?,
            "415",
        ),
        (
            harness.control.as_str(),
            "application/json",
            vec![b' '; 4097],
            "413",
        ),
        (
            harness.control.as_str(),
            "application/json",
            b"{}".to_vec(),
            "400",
        ),
    ] {
        assert_eq!(
            harness
                .post_to("/control/voice-mute", bearer, mime, &body)
                .await?
                .0,
            expected
        );
    }
    let accepted = submit(&harness, &mute).await?;
    let unmute = setting("unmute-auth", &accepted["state"], false);
    submit(&harness, &unmute).await?;
    let duplicate = submit(&harness, &mute).await?;
    assert_eq!(duplicate["outcome"], "duplicate");
    assert_eq!(duplicate["state"], accepted["state"]);
    assert_eq!(
        control_state(&harness, &harness.control).await?.1["is_muted"],
        false
    );
    let stale = submit(&harness, &setting("stale", &initial, false)).await?;
    assert_eq!(stale["error_code"], "revision_mismatch");
    drop(harness.shutdown().await?);
    let harness = Harness::start(directory.path()).await?;
    let fresh = control_state(&harness, &harness.control).await?.1;
    assert_ne!(fresh["runtime_id"], initial["runtime_id"]);
    assert_eq!(fresh["revision"], 0);
    assert_eq!(
        submit(&harness, &mute).await?["error_code"],
        "runtime_mismatch"
    );
    harness.shutdown().await?;
    Ok(())
}
