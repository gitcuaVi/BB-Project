//! Command API qua HTTP thật với Engine + SQLite thật và clock điều khiển tay.
use live_quiz_game_engine::SessionEngine;
use live_quiz_local_api::auth::LocalAuth;
use live_quiz_local_api::commands::*;
use live_quiz_local_api::*;
use live_quiz_persistence_sqlite::{LocalDatabase, PersistenceError};
use serde_json::{Value, json};
use std::{
    net::SocketAddr,
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
    sync::oneshot,
};
type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

const START_UTC: u64 = 1_794_657_600_000;

#[derive(Default)]
struct ManualClock {
    monotonic: AtomicU64,
    utc_offset: AtomicU64,
}
impl ManualClock {
    fn advance(&self, millis: u64) {
        self.monotonic.fetch_add(millis, Ordering::SeqCst);
        self.utc_offset.fetch_add(millis, Ordering::SeqCst);
    }
}
impl RuntimeClock for ManualClock {
    fn monotonic_ms(&self) -> u64 {
        self.monotonic.load(Ordering::SeqCst)
    }
    fn unix_millis(&self) -> u64 {
        START_UTC + self.utc_offset.load(Ordering::SeqCst)
    }
}

fn classify(error: &PersistenceError) -> StoreFailure {
    match error {
        PersistenceError::GamePackUnavailable => StoreFailure::ContentUnavailable,
        PersistenceError::SessionInUse => StoreFailure::SessionInUse,
        _ => StoreFailure::Other,
    }
}

/// Database với pack-1@1.0.0 ready, hai câu enabled lấy từ fixture contract.
fn seeded_database(root: &Path) -> TestResult<LocalDatabase> {
    let path = root.join("local.sqlite");
    drop(LocalDatabase::open(&path)?);
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../contracts/fixtures/game-pack-content/valid/mixed-question-types.json"
    ))?;
    let connection = rusqlite::Connection::open(&path)?;
    connection.execute_batch(
        "INSERT INTO content_packages (package_id,game_pack_id,game_pack_version,manifest_json,manifest_sha256,status)
         VALUES ('package-1','pack-1','1.0.0','{}','aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa','ready');
         INSERT INTO game_packs (package_id,title,category_id) VALUES ('package-1','Test pack','category-1');",
    )?;
    for (position, question) in fixture["message"]["questions"]
        .as_array()
        .ok_or("questions")?
        .iter()
        .take(2)
        .enumerate()
    {
        connection.execute(
            "INSERT INTO questions (package_id,question_id,position,question_json) VALUES ('package-1',?1,?2,?3)",
            rusqlite::params![
                question["question_id"].as_str().ok_or("question_id")?,
                i64::try_from(position + 1)?,
                serde_json::to_string(question)?
            ],
        )?;
    }
    drop(connection);
    Ok(LocalDatabase::open(&path)?)
}

struct Harness {
    address: SocketAddr,
    control: String,
    overlay: String,
    clock: Arc<ManualClock>,
    runtime: CommandRuntime<LocalDatabase>,
    stop: oneshot::Sender<()>,
    serving: tokio::task::JoinHandle<Result<(), BootstrapError>>,
}
impl Harness {
    async fn start(root: &Path) -> TestResult<Self> {
        let engine = SessionEngine::open(seeded_database(root)?)?;
        let clock = Arc::new(ManualClock::default());
        let config = CommandRuntimeConfig {
            poll_interval: Duration::from_millis(5),
            ..CommandRuntimeConfig::standard()?
        };
        let runtime = CommandRuntime::spawn(engine, classify, clock.clone(), config)?;
        let (auth, control) = LocalAuth::generate()?;
        let overlay = auth.issue_overlay(voice::OverlayClientId::new("overlay-1")?)?;
        let overlay_root = root.join("overlay");
        std::fs::create_dir_all(&overlay_root)?;
        std::fs::write(
            overlay_root.join("index.html"),
            format!("<meta http-equiv=\"Content-Security-Policy\" content=\"{OVERLAY_CSP}\">"),
        )?;
        let server = BoundServer::bind(BootstrapConfig {
            lock_path: root.join("server.lock"),
            preferred_port: None,
            overlay: OverlayAssets::load(&overlay_root)?,
            voice: None,
            commands: Some(CommandApi::new(auth, runtime.handle())),
        })
        .await?;
        let address = server.address();
        let (stop, receiver) = oneshot::channel();
        let serving = tokio::spawn(server.serve(async {
            let _ = receiver.await;
        }));
        Ok(Self {
            address,
            control: control.expose().to_owned(),
            overlay: overlay.expose().to_owned(),
            clock,
            runtime,
            stop,
            serving,
        })
    }

    async fn post(
        &self,
        token: &str,
        content_type: &str,
        body: &[u8],
    ) -> TestResult<(String, Value)> {
        let mut stream = TcpStream::connect(self.address).await?;
        let mut request = format!(
            "POST /control/commands HTTP/1.1\r\nHost: {}\r\nConnection: close\r\nAuthorization: Bearer {token}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\n\r\n",
            self.address,
            body.len()
        )
        .into_bytes();
        request.extend_from_slice(body);
        stream.write_all(&request).await?;
        let mut raw = Vec::new();
        tokio::time::timeout(Duration::from_secs(5), stream.read_to_end(&mut raw)).await??;
        let split = raw
            .windows(4)
            .position(|window| window == b"\r\n\r\n")
            .ok_or("no header terminator")?;
        let status = String::from_utf8(raw.get(9..12).ok_or("status")?.to_vec())?;
        let body = raw.get(split + 4..).unwrap_or_default();
        let json = if body.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(body)?
        };
        Ok((status, json))
    }

    async fn command(&self, command: Value) -> TestResult<Value> {
        let (status, body) = self
            .post(
                &self.control,
                "application/json",
                &serde_json::to_vec(&command)?,
            )
            .await?;
        assert_eq!(status, "200", "{command}");
        Ok(body)
    }

    /// Gửi command với ID mới cho tới khi Engine (đang poll timer) chấp nhận.
    async fn until_accepted(
        &self,
        prefix: &str,
        build: impl Fn(&str) -> Value,
    ) -> TestResult<Value> {
        for attempt in 0..400 {
            let result = self.command(build(&format!("{prefix}-{attempt}"))).await?;
            if result["outcome"] == "accepted" {
                return Ok(result);
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        Err(format!("{prefix} never accepted").into())
    }

    async fn shutdown(self) -> TestResult<SessionEngine<LocalDatabase>> {
        self.stop.send(()).map_err(|_| "shutdown")?;
        self.serving.await??;
        let runtime = self.runtime;
        Ok(tokio::task::spawn_blocking(move || runtime.shutdown()).await??)
    }
}

fn command(id: &str, command_type: &str, session: Option<&str>, payload: Value) -> Value {
    let mut command = json!({
        "schema_version": 1,
        "command_id": id,
        "command_type": command_type,
        "actor": {"role": "control", "client_id": "studio-window-1"},
        "issued_at": "2026-11-14T12:00:00.000Z",
        "payload": payload,
    });
    if let Some(session) = session {
        command["session_id"] = json!(session);
    }
    command
}

fn start_session(id: &str) -> Value {
    command(
        id,
        "start_session",
        None,
        json!({"game_pack_id": "pack-1", "game_pack_version": "1.0.0"}),
    )
}

fn state(session: &str, round: &str) -> Value {
    json!({"session_state": session, "round_state": round})
}

#[tokio::test]
async fn session_and_round_commands_follow_contract_with_duplicates_and_error_codes() -> TestResult
{
    let directory = tempfile::tempdir()?;
    let harness = Harness::start(directory.path()).await?;

    let started = harness.command(start_session("session-1")).await?;
    assert_eq!(started["outcome"], "accepted");
    assert_eq!(started["effect"]["session_id"], "session-1");
    assert_eq!(
        started["effect"]["resulting_state"],
        state("active", "idle")
    );
    assert_eq!(started["processed_at"], "2026-11-14T12:00:00.000Z");

    // Retry sau khi clock đổi vẫn trả nguyên kết quả gốc.
    harness.clock.advance(1000);
    let retried = harness.command(start_session("session-1")).await?;
    assert_eq!(retried["outcome"], "duplicate");
    assert_eq!(retried["original_outcome"], "accepted");
    assert_eq!(retried["processed_at"], started["processed_at"]);
    assert_eq!(retried["effect"], started["effect"]);

    let mut changed = start_session("session-1");
    changed["payload"]["game_pack_version"] = json!("2.0.0");
    let conflict = harness.command(changed).await?;
    assert_eq!(conflict["error"]["code"], "command_id_conflict");
    let in_use = harness.command(start_session("session-2")).await?;
    assert_eq!(in_use["error"]["code"], "session_already_active");
    assert_eq!(in_use["error"]["category"], "conflict");

    let missing_question = harness
        .command(command(
            "prepare-missing",
            "prepare_round",
            Some("session-1"),
            json!({"question_id": "question-unknown"}),
        ))
        .await?;
    assert_eq!(missing_question["error"]["code"], "question_not_found");

    let mut prepare = command("round-1", "prepare_round", Some("session-1"), json!({}));
    prepare["expected_state"] = state("active", "idle");
    let prepared = harness.command(prepare).await?;
    assert_eq!(prepared["effect"]["round_id"], "round-1");
    assert_eq!(
        prepared["effect"]["resulting_state"],
        state("active", "preparing")
    );

    let pause = harness
        .command(command(
            "pause-mid-round",
            "pause_session",
            Some("session-1"),
            json!({}),
        ))
        .await?;
    assert_eq!(pause["error"]["code"], "invalid_transition");
    assert_eq!(pause["error"]["actual_state"], state("active", "preparing"));
    // Rejection được cache: retry trả duplicate của rejected.
    let pause_retry = harness
        .command(command(
            "pause-mid-round",
            "pause_session",
            Some("session-1"),
            json!({}),
        ))
        .await?;
    assert_eq!(pause_retry["outcome"], "duplicate");
    assert_eq!(pause_retry["original_outcome"], "rejected");
    assert_eq!(pause_retry["error"], pause["error"]);

    let mut stale = command(
        "resume-stale",
        "resume_session",
        Some("session-1"),
        json!({}),
    );
    stale["expected_state"] = state("paused", "idle");
    let mismatch = harness.command(stale).await?;
    assert_eq!(mismatch["error"]["code"], "expected_state_mismatch");
    assert_eq!(
        mismatch["error"]["actual_state"],
        state("active", "preparing")
    );

    let wrong_round = harness
        .command(command(
            "start-wrong",
            "start_round",
            Some("session-1"),
            json!({"round_id": "round-other"}),
        ))
        .await?;
    assert_eq!(wrong_round["error"]["code"], "round_mismatch");
    let wrong_session = harness
        .command(command(
            "pause-other",
            "pause_session",
            Some("session-x"),
            json!({}),
        ))
        .await?;
    assert_eq!(wrong_session["error"]["code"], "session_not_found");

    let round_target = json!({"round_id": "round-1"});
    let countdown = harness
        .command(command(
            "start-1",
            "start_round",
            Some("session-1"),
            round_target.clone(),
        ))
        .await?;
    assert_eq!(
        countdown["effect"]["resulting_state"],
        state("active", "countdown")
    );
    // Worker poll mở cửa sổ đáp án sau countdown 3 giây theo clock inject.
    harness.clock.advance(3_100);
    let closed = harness
        .until_accepted("close", |id| {
            command(id, "close_round", Some("session-1"), round_target.clone())
        })
        .await?;
    assert_eq!(
        closed["effect"]["resulting_state"],
        state("active", "scoring")
    );
    let replay = harness
        .command(command(
            "replay-1",
            "replay_voice",
            Some("session-1"),
            round_target.clone(),
        ))
        .await?;
    assert_eq!(replay["error"]["code"], "voice_unavailable");
    assert_eq!(replay["error"]["category"], "unavailable");
    // Scoring → announcing → voice timeout (15 giây) → showing_result, rồi mới complete được.
    harness.clock.advance(16_000);
    let completed = harness
        .until_accepted("complete", |id| {
            command(id, "complete_session", Some("session-1"), json!({}))
        })
        .await?;
    assert_eq!(
        completed["effect"]["resulting_state"],
        state("completed", "idle")
    );

    let engine = harness.shutdown().await?;
    assert!(engine.snapshot().is_some_and(|s| s.state().is_terminal()));
    Ok(())
}

#[tokio::test]
async fn transport_auth_validation_and_exhausted_questions() -> TestResult {
    let directory = tempfile::tempdir()?;
    let harness = Harness::start(directory.path()).await?;
    let body = serde_json::to_vec(&start_session("session-1"))?;
    assert_eq!(
        harness.post("wrong", "application/json", &body).await?.0,
        "401"
    );
    assert_eq!(
        harness
            .post(&harness.overlay, "application/json", &body)
            .await?
            .0,
        "403"
    );
    assert_eq!(
        harness.post(&harness.control, "text/plain", &body).await?.0,
        "415"
    );
    assert_eq!(
        harness
            .post(
                &harness.control,
                "application/json",
                &vec![b' '; 16 * 1024 + 1]
            )
            .await?
            .0,
        "413"
    );
    assert_eq!(
        harness
            .post(&harness.control, "application/json", b"{")
            .await?
            .0,
        "400"
    );
    let mut future = start_session("future");
    future["schema_version"] = json!(2);
    let unsupported = harness.command(future).await?;
    assert_eq!(unsupported["error"]["code"], "unsupported_schema_version");
    let mut overlay_actor = start_session("overlay-actor");
    overlay_actor["actor"]["role"] = json!("overlay");
    assert_eq!(
        harness.command(overlay_actor).await?["error"]["code"],
        "invalid_command"
    );

    let unavailable = harness
        .command(command(
            "missing-pack",
            "start_session",
            None,
            json!({"game_pack_id": "pack-404", "game_pack_version": "1.0.0"}),
        ))
        .await?;
    assert_eq!(unavailable["error"]["code"], "game_pack_unavailable");
    let no_session = harness
        .command(command(
            "pause-none",
            "pause_session",
            Some("session-1"),
            json!({}),
        ))
        .await?;
    assert_eq!(no_session["error"]["code"], "session_not_found");

    harness.command(start_session("session-1")).await?;
    for round in ["round-1", "round-2"] {
        let prepared = harness
            .command(command(
                round,
                "prepare_round",
                Some("session-1"),
                json!({}),
            ))
            .await?;
        assert_eq!(prepared["outcome"], "accepted", "{prepared}");
        let skipped = harness
            .command(command(
                &format!("skip-{round}"),
                "skip_round",
                Some("session-1"),
                json!({"round_id": round}),
            ))
            .await?;
        assert_eq!(
            skipped["effect"]["resulting_state"],
            state("active", "idle")
        );
    }
    let exhausted = harness
        .command(command(
            "round-3",
            "prepare_round",
            Some("session-1"),
            json!({}),
        ))
        .await?;
    assert_eq!(exhausted["error"]["code"], "no_remaining_questions");
    harness.shutdown().await?;
    Ok(())
}

#[tokio::test]
async fn command_route_fails_closed_without_engine() -> TestResult {
    let directory = tempfile::tempdir()?;
    let overlay_root = directory.path().join("overlay");
    std::fs::create_dir_all(&overlay_root)?;
    std::fs::write(
        overlay_root.join("index.html"),
        format!("<meta http-equiv=\"Content-Security-Policy\" content=\"{OVERLAY_CSP}\">"),
    )?;
    let server = BoundServer::bind(BootstrapConfig {
        lock_path: directory.path().join("server.lock"),
        preferred_port: None,
        overlay: OverlayAssets::load(&overlay_root)?,
        voice: None,
        commands: None,
    })
    .await?;
    let address = server.address();
    let (stop, receiver) = oneshot::channel();
    let serving = tokio::spawn(server.serve(async {
        let _ = receiver.await;
    }));
    let mut stream = TcpStream::connect(address).await?;
    stream
        .write_all(
            format!("POST /control/commands HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\nContent-Length: 0\r\n\r\n")
                .as_bytes(),
        )
        .await?;
    let mut response = String::new();
    stream.read_to_string(&mut response).await?;
    assert!(response.starts_with("HTTP/1.1 503"), "{response}");
    stop.send(()).map_err(|_| "shutdown")?;
    serving.await??;
    Ok(())
}
