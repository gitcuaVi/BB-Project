//! 15.02b Windows smoke test for the OBS audio mixer and Browser Source.
#![cfg(windows)]
#[path = "obs_voice/diagnostics.rs"]
mod diagnostics;
#[path = "obs_voice/memory.rs"]
mod memory;
#[path = "obs_voice/soak.rs"]
mod soak;
mod support;

use base64::{Engine as _, engine::general_purpose::STANDARD};
use futures_util::{SinkExt, StreamExt};
use live_quiz_local_api::OverlayAssets;
use live_quiz_voice_runtime::{BreakerPolicy, ClipLibrary, FallbackSynthesizer};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    net::TcpListener,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::Arc,
    time::Duration,
};
use support::*;
use tokio::{
    net::TcpStream,
    time::{sleep, timeout},
};
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async, tungstenite::Message};

const INPUT: &str = "LQS Overlay Smoke";
const AUDIBLE_PEAK: f64 = 0.01;

struct PortableObs(Child);
impl Drop for PortableObs {
    fn drop(&mut self) {
        if matches!(self.0.try_wait(), Ok(None)) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
}

fn copy_directory(source: &Path, destination: &Path) -> std::io::Result<()> {
    fs::create_dir_all(destination)?;
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let target = destination.join(entry.file_name());
        let kind = entry.file_type()?;
        if kind.is_dir() {
            copy_directory(&entry.path(), &target)?;
        } else if kind.is_file() {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

fn launch(
    installation: &Path,
    portable: &Path,
    port: u16,
    password: &str,
) -> TestResult<PortableObs> {
    for directory in ["bin", "data", "obs-plugins"] {
        copy_directory(&installation.join(directory), &portable.join(directory))?;
    }
    let config = portable.join("config/obs-studio");
    let websocket = config.join("plugin_config/obs-websocket");
    fs::create_dir_all(&websocket)?;
    fs::write(
        websocket.join("config.json"),
        serde_json::to_vec(&json!({
            "first_load":false,"server_enabled":true,"server_port":port,"alerts_enabled":false,
            "auth_required":true,"server_password":password
        }))?,
    )?;
    for ini in ["global.ini", "user.ini"] {
        fs::write(config.join(ini), "[General]\nFirstRun=false\n")?;
    }
    let scenes = config.join("basic/scenes");
    fs::create_dir_all(&scenes)?;
    fs::write(
        scenes.join("Smoke.json"),
        serde_json::to_vec(&json!({
            "name":"Smoke","current_scene":"Scene","current_program_scene":"Scene",
            "scene_order":[{"name":"Scene"}],
            "sources":[{"name":"Scene","id":"scene","versioned_id":"scene","settings":{"items":[]}}]
        }))?,
    )?;
    let bin = portable.join("bin/64bit");
    Ok(PortableObs(
        Command::new(bin.join("obs64.exe"))
            .current_dir(&bin)
            .args([
                "--portable",
                "--multi",
                "--disable-updater",
                "--only-bundled-plugins",
                "--disable-missing-files-check",
                "--minimize-to-tray",
                "--collection",
                "Smoke",
            ])
            .creation_flags(0x08000000)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?,
    ))
}

struct ObsClient {
    socket: WebSocketStream<MaybeTlsStream<TcpStream>>,
    sequence: u32,
    has_audio_peak: bool,
    quiet_samples: u8,
}

#[derive(Debug)]
struct ObsRequestFailure {
    method: String,
    code: u64,
}

impl std::fmt::Display for ObsRequestFailure {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "OBS rejected {}: status {}",
            self.method, self.code
        )
    }
}

impl std::error::Error for ObsRequestFailure {}

impl ObsClient {
    async fn connect(process: &mut PortableObs, port: u16, password: &str) -> TestResult<Self> {
        let endpoint = format!("ws://127.0.0.1:{port}");
        let socket = timeout(Duration::from_secs(30), async {
            loop {
                if process.0.try_wait()?.is_some() {
                    return Err(Box::<dyn std::error::Error>::from(
                        "Portable OBS exited during startup",
                    ));
                }
                if let Ok((socket, _)) = connect_async(&endpoint).await {
                    return Ok(socket);
                }
                sleep(Duration::from_millis(100)).await;
            }
        })
        .await??;
        let mut client = Self {
            socket,
            sequence: 0,
            has_audio_peak: false,
            quiet_samples: 0,
        };
        let hello = client.receive().await?;
        if hello["op"] != 0 {
            return Err("Expected OBS Hello".into());
        }
        let auth = &hello["d"]["authentication"];
        let salt = auth["salt"]
            .as_str()
            .ok_or("OBS did not require authentication")?;
        let challenge = auth["challenge"]
            .as_str()
            .ok_or("OBS authentication missing challenge")?;
        let secret = STANDARD.encode(Sha256::digest(format!("{password}{salt}")));
        let authentication = STANDARD.encode(Sha256::digest(format!("{secret}{challenge}")));
        client.send(json!({"op":1,"d":{"rpcVersion":1,"authentication":authentication,"eventSubscriptions":65536}})).await?;
        if client.receive().await?["op"] != 2 {
            return Err("OBS identification failed".into());
        }
        Ok(client)
    }

    async fn send(&mut self, value: Value) -> TestResult {
        self.socket.send(Message::text(value.to_string())).await?;
        Ok(())
    }

    async fn receive(&mut self) -> TestResult<Value> {
        timeout(Duration::from_secs(5), async {
            while let Some(frame) = self.socket.next().await {
                if let Message::Text(text) = frame? {
                    let message: Value = serde_json::from_str(&text)?;
                    if message["op"] == 5 && message["d"]["eventType"] == "InputVolumeMeters" {
                        self.observe_meters(&message["d"]["eventData"]["inputs"]);
                    }
                    return Ok(message);
                }
            }
            Err("OBS WebSocket closed".into())
        })
        .await?
    }

    fn observe_meters(&mut self, inputs: &Value) {
        let peak = inputs
            .as_array()
            .into_iter()
            .flatten()
            .filter(|input| input["inputName"] == INPUT)
            .flat_map(|input| input["inputLevelsMul"].as_array().into_iter().flatten())
            .filter_map(|channel| channel[1].as_f64())
            .reduce(f64::max);
        if let Some(peak) = peak {
            if peak > AUDIBLE_PEAK {
                self.has_audio_peak = true;
                self.quiet_samples = 0;
            } else {
                self.quiet_samples = self.quiet_samples.saturating_add(1);
            }
        }
    }

    async fn reset_audio_measurement(&mut self) -> TestResult {
        self.quiet_samples = 0;
        timeout(Duration::from_secs(5), async {
            while self.quiet_samples < 3 {
                self.receive().await?;
            }
            self.has_audio_peak = false;
            Ok(())
        })
        .await
        .map_err(|_| "OBS input did not return to silence between clips")?
    }

    async fn request(&mut self, method: &str, params: Value) -> TestResult<Value> {
        self.sequence += 1;
        let id = self.sequence.to_string();
        self.send(json!({"op":6,"d":{"requestType":method,"requestId":id,"requestData":params}}))
            .await?;
        timeout(Duration::from_secs(10), async {
            loop {
                let message = self.receive().await?;
                let response = &message["d"];
                if message["op"] == 7 && response["requestId"] == id {
                    if response["requestStatus"]["result"] != true {
                        let code = response["requestStatus"]["code"]
                            .as_u64()
                            .ok_or("Missing OBS request status code")?;
                        return Err(Box::<dyn std::error::Error>::from(ObsRequestFailure {
                            method: method.into(),
                            code,
                        }));
                    }
                    return Ok(response["responseData"].clone());
                }
            }
        })
        .await?
    }

    async fn wait_for_program_scene(&mut self) -> TestResult<String> {
        timeout(Duration::from_secs(15), async {
            loop {
                match self.request("GetCurrentProgramScene", json!({})).await {
                    Ok(scene) => {
                        return scene["currentProgramSceneName"]
                            .as_str()
                            .map(str::to_owned)
                            .ok_or_else(|| "No OBS program scene".into());
                    }
                    // WebSocket starts before OBS finishes loading the scene collection.
                    Err(error)
                        if error
                            .downcast_ref::<ObsRequestFailure>()
                            .is_some_and(|failure| failure.code == 207) =>
                    {
                        sleep(Duration::from_millis(100)).await;
                    }
                    Err(error) => return Err(error),
                }
            }
        })
        .await
        .map_err(|_| "OBS did not finish loading the scene collection")?
    }

    async fn capture_picture(
        &mut self,
        scale_to: Option<(u32, u32)>,
    ) -> TestResult<image::RgbImage> {
        let mut params = json!({"sourceName": INPUT, "imageFormat": "png"});
        if let Some((width, height)) = scale_to {
            params["imageWidth"] = json!(width);
            params["imageHeight"] = json!(height);
        }
        let screenshot = self.request("GetSourceScreenshot", params).await?;
        let png = screenshot["imageData"]
            .as_str()
            .and_then(|value| value.strip_prefix("data:image/png;base64,"))
            .ok_or("Missing OBS screenshot")?;
        Ok(image::load_from_memory(&STANDARD.decode(png)?)?.to_rgb8())
    }

    async fn wait_for_picture(&mut self) -> TestResult {
        timeout(Duration::from_secs(20), async {
            loop {
                let frame = self.capture_picture(Some((180, 320))).await?;
                // A loaded countdown frame contains readable light text over the dark overlay.
                if frame
                    .pixels()
                    .filter(|pixel| pixel.0.iter().all(|value| *value > 200))
                    .take(20)
                    .count()
                    == 20
                {
                    return Ok(());
                }
                sleep(Duration::from_millis(100)).await;
            }
        })
        .await
        .map_err(|_| "OBS Browser Source did not render a readable frame")?
    }

    async fn wait_for_voice(&mut self, db: &rusqlite::Connection, job: &str) -> TestResult {
        use rusqlite::OptionalExtension;
        let read_status = || -> rusqlite::Result<Option<String>> {
            db.query_row(
                "SELECT status FROM voice_jobs WHERE voice_job_id=?1",
                [job],
                |row| row.get(0),
            )
            .optional()
        };
        let mut status_poll = tokio::time::interval(Duration::from_millis(100));
        status_poll.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        let observation = timeout(Duration::from_secs(15), async {
            loop {
                match read_status()?.as_deref() {
                    Some("completed") if self.has_audio_peak => return Ok(()),
                    None | Some("queued" | "completed") => {}
                    Some(status) => {
                        return Err(format!(
                            "OBS voice ended as {status} for {job} (mixer_peak={})",
                            self.has_audio_peak
                        )
                        .into());
                    }
                }
                tokio::select! {
                    message = self.receive() => { message?; }
                    _ = status_poll.tick() => {}
                }
            }
        })
        .await;
        match observation {
            Ok(result) => result,
            Err(_) => {
                let status = read_status()?;
                Err(format!(
                    "OBS voice observation expired for {job} (mixer_peak={}, sqlite_status={})",
                    self.has_audio_peak,
                    status.as_deref().unwrap_or("missing"),
                )
                .into())
            }
        }
    }
}

async fn start_obs(
    directory: &Path,
    (width, height): (u32, u32),
) -> TestResult<(PortableObs, ObsClient, Harness)> {
    let installation = PathBuf::from(
        std::env::var_os("LQS_TEST_OBS_ROOT")
            .ok_or("Set LQS_TEST_OBS_ROOT to the OBS installation directory")?,
    );
    let mut random = [0; 32];
    getrandom::fill(&mut random).map_err(|_| "Could not generate temporary OBS credentials")?;
    let password = STANDARD.encode(random);
    let port = TcpListener::bind("127.0.0.1:0")?.local_addr()?.port();
    let mut process = launch(&installation, &directory.join("obs"), port, &password)?;
    let mut obs = ObsClient::connect(&mut process, port, &password).await?;
    let bundle = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../apps/overlay/dist");
    let isolated_bundle = directory.join("overlay-dist");
    copy_directory(&bundle, &isolated_bundle)?;
    let provider = FallbackSynthesizer::new(
        None,
        ClipLibrary::chimes(),
        BreakerPolicy::default(),
        Arc::new(|| 0),
    );
    let harness = Harness::start_with_overlay(
        directory,
        Arc::new(provider),
        OverlayAssets::load(&isolated_bundle)?,
    )
    .await?;
    let scene = obs.wait_for_program_scene().await?;
    obs.request("CreateInput", json!({
        "sceneName":scene,"inputName":INPUT,"inputKind":"browser_source","sceneItemEnabled":true,
        "inputSettings":{"url":format!("http://{}/overlay/?token={}&client=overlay-1",harness.address,harness.overlay),
        "width":width,"height":height,"reroute_audio":true}
    })).await?;
    Ok((process, obs, harness))
}

#[tokio::test]
#[ignore = "Requires Windows OBS Studio, a desktop session and the built Overlay bundle"]
async fn obs_browser_source_outputs_audio_and_acknowledges_original_and_replay() -> TestResult {
    check_browser_source((1080, 1920)).await
}

#[tokio::test]
#[ignore = "Requires Windows OBS Studio, a desktop session and the built Overlay bundle"]
async fn obs_browser_source_outputs_audio_and_acknowledges_original_and_replay_at_720p()
-> TestResult {
    check_browser_source((720, 1280)).await
}

async fn check_browser_source(dimensions: (u32, u32)) -> TestResult {
    let directory = tempfile::tempdir()?;
    let (process, mut obs, harness) = start_obs(directory.path(), dimensions).await?;
    harness.command(start_session("session-1")).await?;
    harness
        .command(command(
            "round-1",
            "prepare_round",
            Some("session-1"),
            json!({}),
        ))
        .await?;
    let round = json!({"round_id":"round-1"});
    let started = harness
        .command(command(
            "start",
            "start_round",
            Some("session-1"),
            round.clone(),
        ))
        .await?;
    assert_eq!(started["outcome"], "accepted");
    obs.wait_for_picture().await?;
    assert_eq!(obs.capture_picture(None).await?.dimensions(), dimensions);
    let db = rusqlite::Connection::open(directory.path().join("local.sqlite"))?;
    harness.clock.advance(3100);
    harness
        .until_accepted("close", |id| {
            command(id, "close_round", Some("session-1"), round.clone())
        })
        .await?;
    obs.wait_for_voice(&db, "round-1").await?;
    obs.reset_audio_measurement().await?;
    let replay = harness
        .command(command(
            "replay-1",
            "replay_voice",
            Some("session-1"),
            round,
        ))
        .await?;
    assert_eq!(replay["outcome"], "accepted");
    obs.wait_for_voice(&db, "replay-1").await?;
    obs.request("RemoveInput", json!({"inputName": INPUT}))
        .await?;
    drop(obs);
    drop(process);
    harness.shutdown().await?;
    Ok(())
}
