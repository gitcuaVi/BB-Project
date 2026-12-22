//! Harness dùng chung: Engine + SQLite thật, clock điều khiển tay, server loopback đủ service.
#![allow(dead_code)] // mỗi integration test binary dùng một phần harness.
use live_quiz_game_engine::SessionEngine;
use live_quiz_local_api::auth::LocalAuth;
use live_quiz_local_api::commands::*;
use live_quiz_local_api::sync::StateSyncApi;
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
pub type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

const START_UTC: u64 = 1_794_657_600_000;
/// Dài hơn voice timeout 15 giây của `RoundTiming::standard`.
const ANNOUNCEMENT_EXPIRY_MS: u64 = 16_000;

#[derive(Default)]
pub struct ManualClock {
    monotonic: AtomicU64,
    utc_offset: AtomicU64,
}
impl ManualClock {
    pub fn advance(&self, millis: u64) {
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

pub fn classify(error: &PersistenceError) -> StoreFailure {
    match error {
        PersistenceError::GamePackUnavailable => StoreFailure::ContentUnavailable,
        PersistenceError::SessionInUse => StoreFailure::SessionInUse,
        _ => StoreFailure::Other,
    }
}

/// Database với pack-1@1.0.0 ready, hai câu enabled lấy từ fixture contract.
pub fn seeded_database(root: &Path) -> TestResult<LocalDatabase> {
    let path = root.join("local.sqlite");
    drop(LocalDatabase::open(&path)?);
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../contracts/fixtures/game-pack-content/valid/mixed-question-types.json"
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

pub fn overlay_assets(root: &Path) -> TestResult<OverlayAssets> {
    let overlay_root = root.join("overlay");
    std::fs::create_dir_all(&overlay_root)?;
    std::fs::write(
        overlay_root.join("index.html"),
        format!("<meta http-equiv=\"Content-Security-Policy\" content=\"{OVERLAY_CSP}\">"),
    )?;
    Ok(OverlayAssets::load(&overlay_root)?)
}

pub struct Harness {
    pub address: SocketAddr,
    pub control: String,
    pub overlay: String,
    pub clock: Arc<ManualClock>,
    runtime: CommandRuntime<LocalDatabase>,
    stop: oneshot::Sender<()>,
    serving: tokio::task::JoinHandle<Result<(), BootstrapError>>,
}
impl Harness {
    pub async fn start(root: &Path) -> TestResult<Self> {
        Self::start_inner(root, None, overlay_assets(root)?).await
    }

    /// Harness có Voice Runtime với provider do test cung cấp.
    pub async fn start_with_voice(
        root: &Path,
        synthesizer: Arc<dyn live_quiz_voice_runtime::SpeechSynthesizer>,
    ) -> TestResult<Self> {
        Self::start_with_overlay(root, synthesizer, overlay_assets(root)?).await
    }

    pub async fn start_with_overlay(
        root: &Path,
        synthesizer: Arc<dyn live_quiz_voice_runtime::SpeechSynthesizer>,
        assets: OverlayAssets,
    ) -> TestResult<Self> {
        Self::start_inner(root, Some(synthesizer), assets).await
    }

    async fn start_inner(
        root: &Path,
        synthesizer: Option<Arc<dyn live_quiz_voice_runtime::SpeechSynthesizer>>,
        assets: OverlayAssets,
    ) -> TestResult<Self> {
        let database_path = root.join("local.sqlite");
        let database = if database_path.exists() {
            LocalDatabase::open(&database_path)?
        } else {
            seeded_database(root)?
        };
        let engine = SessionEngine::open(database)?;
        let clock = Arc::new(ManualClock::default());
        let config = CommandRuntimeConfig {
            poll_interval: Duration::from_millis(5),
            ..CommandRuntimeConfig::standard()?
        };
        let runtime = match synthesizer {
            Some(synthesizer) => CommandRuntime::spawn_with_voice(
                engine,
                classify,
                clock.clone(),
                config,
                synthesizer,
            )?,
            None => CommandRuntime::spawn(engine, classify, clock.clone(), config)?,
        };
        let (auth, control) = LocalAuth::generate()?;
        let overlay = auth.issue_overlay(voice::OverlayClientId::new("overlay-1")?)?;
        let server = BoundServer::bind(BootstrapConfig {
            lock_path: root.join("server.lock"),
            preferred_port: None,
            overlay: assets,
            services: RuntimeServices {
                commands: Some(CommandApi::new(auth.clone(), runtime.handle())),
                state: Some(StateSyncApi::new(auth.clone(), runtime.state_stream())),
                voice: runtime.voice_playback(auth.clone()),
                events: Some(EventIngressApi::new(auth, runtime.handle())),
                question_images: None,
            },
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

    /// Native controls on the same worker, to read a round the way Studio does.
    pub fn native_session(&self) -> NativeSessionControl {
        NativeSessionControl::new(self.runtime.handle(), Readiness::default())
    }

    pub async fn post(
        &self,
        token: &str,
        content_type: &str,
        body: &[u8],
    ) -> TestResult<(String, Value)> {
        self.post_to("/control/commands", token, content_type, body)
            .await
    }

    pub async fn post_to(
        &self,
        path: &str,
        token: &str,
        content_type: &str,
        body: &[u8],
    ) -> TestResult<(String, Value)> {
        let mut stream = TcpStream::connect(self.address).await?;
        let mut request = format!(
            "POST {path} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\nAuthorization: Bearer {token}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\n\r\n",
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

    pub async fn command(&self, command: Value) -> TestResult<Value> {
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
    pub async fn until_accepted(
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

    /// Để giai đoạn công bố của vòng hết hạn. Hạn tính từ lượt poll đưa vòng vào announcing,
    /// nên phải thấy state đó trước khi tua clock; tua sớm thì hạn dời theo và không bao giờ tới.
    pub async fn expire_announcement(&self) -> TestResult {
        let controls = NativeRoundControl::new(self.runtime.handle());
        for _ in 0..400 {
            let status = controls.status().await?.ok_or("no session")?;
            if serde_json::to_value(status.round_state)? == "announcing" {
                self.clock.advance(ANNOUNCEMENT_EXPIRY_MS);
                return Ok(());
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        Err("the round never reached announcing".into())
    }

    pub async fn shutdown(self) -> TestResult<SessionEngine<LocalDatabase>> {
        self.stop.send(()).map_err(|_| "shutdown")?;
        self.serving.await??;
        let runtime = self.runtime;
        Ok(tokio::task::spawn_blocking(move || runtime.shutdown()).await??)
    }
}

pub fn command(id: &str, command_type: &str, session: Option<&str>, payload: Value) -> Value {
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

pub fn start_session(id: &str) -> Value {
    command(
        id,
        "start_session",
        None,
        json!({"game_pack_id": "pack-1", "game_pack_version": "1.0.0"}),
    )
}

pub fn state(session: &str, round: &str) -> Value {
    json!({"session_state": session, "round_state": round})
}
