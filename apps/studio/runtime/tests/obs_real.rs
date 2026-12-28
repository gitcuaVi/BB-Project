//! 11.05 `ObsLink` against a real OBS: a temporary copy with its own port, password and music.
#![cfg(windows)]
#[allow(dead_code)]
#[path = "../../../../crates/local-api/tests/obs_voice/portable.rs"]
mod portable;

use base64::{Engine, engine::general_purpose::STANDARD};
use futures_util::{SinkExt, StreamExt};
use live_quiz_obs_integration::{ObsClient, ObsEndpoint, ObsError};
use live_quiz_studio_runtime::obs_link::{
    ObsLink, ObsLinkError, ObsSettings, ObsWebSocketPassword, journal_path, recover_pending_duck,
};
use portable::PortableObs;
use ring::rand::{SecureRandom, SystemRandom};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    f64::consts::TAU,
    net::TcpListener,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use tokio::{sync::watch, time::sleep};
use tokio_tungstenite::{connect_async, tungstenite::Message};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

const MUSIC: &str = "Music";
const ORIGINAL_DB: f64 = -10.0;
const DUCKED_DB: f64 = -25.0;
/// OBS keeps a level as a 32-bit multiplier, so decibels do not come back exactly.
const LEVEL_TOLERANCE_DB: f64 = 0.01;
const METER_TOLERANCE_DB: f64 = 1.0;

struct RealObs {
    process: PortableObs,
    port: u16,
    password: String,
    music_file: PathBuf,
}

impl RealObs {
    fn launch(directory: &Path) -> TestResult<Self> {
        let installation = PathBuf::from(
            std::env::var_os("LQS_TEST_OBS_ROOT")
                .ok_or("Set LQS_TEST_OBS_ROOT to the OBS installation directory")?,
        );
        let mut random = [0; 32];
        SystemRandom::new()
            .fill(&mut random)
            .map_err(|_| "Could not generate a temporary OBS password")?;
        let password = STANDARD.encode(random);
        let port = TcpListener::bind("127.0.0.1:0")?.local_addr()?.port();
        let music_file = directory.join("music.wav");
        std::fs::write(&music_file, steady_tone())?;
        let process = PortableObs::launch_with_sources(
            &installation,
            port,
            &password,
            &music_scene(&music_file, ORIGINAL_DB),
        )?;
        Ok(Self {
            process,
            port,
            password,
            music_file,
        })
    }

    fn password(&self) -> TestResult<ObsWebSocketPassword> {
        Ok(ObsWebSocketPassword::new(&self.password)?)
    }

    fn settings(&self, input: &str) -> TestResult<ObsSettings> {
        Ok(ObsSettings::new(self.port, input, DUCKED_DB)?)
    }

    async fn client(&self) -> TestResult<ObsClient> {
        let endpoint = ObsEndpoint::loopback(self.port);
        let password = self.password()?;
        Ok(ObsClient::connect(&endpoint, Some(&password), Duration::from_secs(5)).await?)
    }

    /// The WebSocket answers before OBS has loaded the scene collection.
    async fn wait_until_loaded(&mut self) -> TestResult {
        let deadline = Instant::now() + Duration::from_secs(30);
        loop {
            if self.process.has_exited()? {
                return Err("OBS exited during startup".into());
            }
            if let Ok(client) = self.client().await
                && client.input_volume_db(MUSIC).await.is_ok()
            {
                return Ok(());
            }
            if Instant::now() >= deadline {
                return Err("OBS did not load the music input".into());
            }
            sleep(Duration::from_millis(100)).await;
        }
    }

    /// Waits for the music level and returns how long that took.
    async fn wait_for_level(&self, expected: f64, limit: Duration) -> TestResult<Duration> {
        let started = Instant::now();
        let client = self.client().await?;
        loop {
            let level = client.input_volume_db(MUSIC).await?;
            if (level - expected).abs() < LEVEL_TOLERANCE_DB {
                return Ok(started.elapsed());
            }
            if started.elapsed() >= limit {
                return Err(format!("music is at {level} dB instead of {expected} dB").into());
            }
            sleep(Duration::from_millis(10)).await;
        }
    }

    /// The peak of the music on the OBS mixer. Only the last reading counts: the first one after
    /// subscribing holds values that OBS has not initialised.
    async fn mixer_peak_db(&self) -> TestResult<f64> {
        sleep(Duration::from_millis(300)).await;
        let (mut socket, _) = connect_async(format!("ws://127.0.0.1:{}", self.port)).await?;
        let hello = next_message(&mut socket).await?;
        let challenge = &hello["d"]["authentication"];
        let field = |name: &str| challenge[name].as_str().ok_or("OBS did not ask to log in");
        let secret = STANDARD.encode(Sha256::digest(format!(
            "{}{}",
            self.password,
            field("salt")?
        )));
        let answer = STANDARD.encode(Sha256::digest(format!("{secret}{}", field("challenge")?)));
        let input_volume_meters = 1 << 16;
        let identify = json!({"op":1,"d":{"rpcVersion":1,"authentication":answer,"eventSubscriptions":input_volume_meters}});
        socket.send(Message::text(identify.to_string())).await?;
        let mut peak = None;
        let deadline = Instant::now() + Duration::from_millis(500);
        while Instant::now() < deadline {
            let message = next_message(&mut socket).await?;
            let inputs = message["d"]["eventData"]["inputs"].as_array();
            let reading = inputs
                .into_iter()
                .flatten()
                .filter(|input| input["inputName"] == MUSIC)
                .flat_map(|input| input["inputLevelsMul"].as_array().into_iter().flatten())
                .filter_map(|channel| channel[1].as_f64())
                .reduce(f64::max);
            peak = reading.or(peak);
        }
        Ok(20.0 * peak.ok_or("OBS did not measure the music")?.log10())
    }
}

async fn next_message<S>(socket: &mut S) -> TestResult<Value>
where
    S: StreamExt<Item = Result<Message, tokio_tungstenite::tungstenite::Error>> + Unpin,
{
    let message = tokio::time::timeout(Duration::from_secs(5), socket.next()).await?;
    let Some(Ok(Message::Text(text))) = message else {
        return Err("OBS closed the meter connection".into());
    };
    Ok(serde_json::from_str(text.as_str())?)
}

/// One second of a 440 Hz tone, which loops without a click.
fn steady_tone() -> Vec<u8> {
    const RATE: u32 = 48_000;
    let samples = (0..RATE).flat_map(|index| {
        let level = (f64::from(index) * 440.0 * TAU / f64::from(RATE)).sin() * 0.5;
        ((level * f64::from(i16::MAX)) as i16).to_le_bytes()
    });
    let data: Vec<u8> = samples.collect();
    let size = RATE * 2;
    let mut wav = Vec::with_capacity(data.len() + 44);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(size + 36).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16_u32.to_le_bytes());
    wav.extend_from_slice(&1_u16.to_le_bytes()); // PCM
    wav.extend_from_slice(&1_u16.to_le_bytes()); // mono
    wav.extend_from_slice(&RATE.to_le_bytes());
    wav.extend_from_slice(&size.to_le_bytes());
    wav.extend_from_slice(&2_u16.to_le_bytes());
    wav.extend_from_slice(&16_u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&size.to_le_bytes());
    wav.extend_from_slice(&data);
    wav
}

fn music_scene(file: &Path, level_db: f64) -> Value {
    let multiplier = 10_f64.powf(level_db / 20.0);
    json!([
        {"name":"Scene","id":"scene","versioned_id":"scene","settings":{
            "id_counter":1,"items":[{"name":MUSIC,"id":1,"visible":true}]}},
        {"name":MUSIC,"id":"ffmpeg_source","versioned_id":"ffmpeg_source","volume":multiplier,"mixers":255,
            "settings":{"local_file":file.to_string_lossy(),"is_local_file":true,"looping":true}}
    ])
}

#[tokio::test]
#[ignore = "Requires Windows OBS Studio and a desktop session"]
async fn lowers_and_restores_the_music_of_a_real_obs() -> TestResult {
    let directory = tempfile::tempdir()?;
    let mut obs = RealObs::launch(directory.path())?;
    let checks = check(&mut obs, directory.path()).await;
    let stopped = obs.process.stop();
    checks?;
    stopped
}

async fn check(obs: &mut RealObs, data: &Path) -> TestResult {
    obs.wait_until_loaded().await?;
    refuses_wrong_settings(obs, data).await?;
    follows_three_announcements(obs, data).await?;
    repairs_the_level_after_studio_dies(obs, data).await?;
    repairs_the_level_after_obs_restarts(obs, data).await
}

async fn refuses_wrong_settings(obs: &RealObs, data: &Path) -> TestResult {
    let (_announcing, signal) = watch::channel(false);
    let link = ObsLink::new(journal_path(data), signal);
    let settings = obs.settings(MUSIC)?;
    let wrong = ObsWebSocketPassword::new("not the password")?;
    assert_eq!(
        link.connect(&settings, Some(&wrong)).await,
        Err(ObsLinkError::Obs(ObsError::AuthFailed))
    );
    assert_eq!(
        link.connect(&settings, None).await,
        Err(ObsLinkError::Obs(ObsError::AuthRequired))
    );
    let password = obs.password()?;
    assert_eq!(
        link.connect(&obs.settings("No such input")?, Some(&password))
            .await,
        Err(ObsLinkError::InputNotFound)
    );
    obs.wait_for_level(ORIGINAL_DB, Duration::ZERO).await?;
    Ok(())
}

async fn follows_three_announcements(obs: &RealObs, data: &Path) -> TestResult {
    let (announcing, signal) = watch::channel(false);
    let link = ObsLink::new(journal_path(data), signal);
    let password = obs.password()?;
    let status = link.connect(&obs.settings(MUSIC)?, Some(&password)).await?;
    assert!(status.is_connected);
    println!("OBS {}", status.obs_version.unwrap_or_default());
    let loud = obs.mixer_peak_db().await?;
    for round in 1..=3 {
        announcing.send(true)?;
        let lowered = obs
            .wait_for_level(DUCKED_DB, Duration::from_secs(2))
            .await?;
        if round == 1 {
            let quiet = obs.mixer_peak_db().await?;
            println!("mixer peak {loud:.1} dB, lowered {quiet:.1} dB");
            let expected = ORIGINAL_DB - DUCKED_DB;
            assert!((loud - quiet - expected).abs() < METER_TOLERANCE_DB);
        }
        if round == 2 {
            // The operator moves the fader meanwhile: the saved level still wins (ADR 0058).
            obs.client().await?.set_input_volume_db(MUSIC, -3.0).await?;
        }
        announcing.send(false)?;
        let restored = obs
            .wait_for_level(ORIGINAL_DB, Duration::from_secs(2))
            .await?;
        println!("round {round}: lowered in {lowered:?}, restored in {restored:?}");
    }
    let after = obs.mixer_peak_db().await?;
    assert!((loud - after).abs() < METER_TOLERANCE_DB);

    announcing.send(true)?;
    obs.wait_for_level(DUCKED_DB, Duration::from_secs(2))
        .await?;
    let status = link.disconnect().await;
    assert!(!status.is_connected && !status.restore_pending);
    obs.wait_for_level(ORIGINAL_DB, Duration::ZERO).await?;
    assert!(!journal_path(data).exists());

    // A muted fader is minus infinity in OBS. It must neither break the link nor be raised.
    let client = obs.client().await?;
    client.set_input_volume_db(MUSIC, -100.0).await?;
    announcing.send(false)?;
    link.connect(&obs.settings(MUSIC)?, Some(&password)).await?;
    announcing.send(true)?;
    sleep(Duration::from_millis(300)).await;
    assert_eq!(link.status().error_code, None);
    obs.wait_for_level(-100.0, Duration::ZERO).await?;
    link.disconnect().await;
    client.set_input_volume_db(MUSIC, ORIGINAL_DB).await?;
    Ok(())
}

async fn repairs_the_level_after_studio_dies(obs: &RealObs, data: &Path) -> TestResult {
    let password = obs.password()?;
    let settings = obs.settings(MUSIC)?;
    {
        let (announcing, signal) = watch::channel(false);
        let link = ObsLink::new(journal_path(data), signal);
        link.connect(&settings, Some(&password)).await?;
        announcing.send(true)?;
        obs.wait_for_level(DUCKED_DB, Duration::from_secs(2))
            .await?;
        // Dropping both without disconnecting leaves what a killed Studio leaves behind.
    }
    obs.wait_for_level(DUCKED_DB, Duration::ZERO).await?;
    assert!(journal_path(data).exists());
    assert!(recover_pending_duck(journal_path(data), &settings, Some(&password)).await?);
    obs.wait_for_level(ORIGINAL_DB, Duration::ZERO).await?;
    assert!(!journal_path(data).exists());
    Ok(())
}

async fn repairs_the_level_after_obs_restarts(obs: &mut RealObs, data: &Path) -> TestResult {
    let (announcing, signal) = watch::channel(false);
    let link = ObsLink::new(journal_path(data), signal);
    let password = obs.password()?;
    link.connect(&obs.settings(MUSIC)?, Some(&password)).await?;
    announcing.send(true)?;
    obs.wait_for_level(DUCKED_DB, Duration::from_secs(2))
        .await?;

    obs.process.kill()?;
    announcing.send(false)?;
    let deadline = Instant::now() + Duration::from_secs(12);
    while !link.status().is_reconnecting {
        assert!(Instant::now() < deadline, "the lost OBS went unnoticed");
        sleep(Duration::from_millis(50)).await;
    }
    assert!(link.status().restore_pending);

    // OBS saves the lowered level when it closes, so it comes back with the music still quiet.
    obs.process
        .start_again(&music_scene(&obs.music_file, DUCKED_DB))?;
    let restarted = Instant::now();
    while !link.status().is_connected {
        assert!(
            restarted.elapsed() < Duration::from_secs(45),
            "Studio did not reconnect: {:?}",
            link.status()
        );
        sleep(Duration::from_millis(50)).await;
    }
    println!(
        "reconnected {:?} after OBS was started",
        restarted.elapsed()
    );
    obs.wait_for_level(ORIGINAL_DB, Duration::from_secs(1))
        .await?;
    assert!(!link.status().restore_pending);
    assert!(!journal_path(data).exists());

    announcing.send(true)?;
    obs.wait_for_level(DUCKED_DB, Duration::from_secs(2))
        .await?;
    announcing.send(false)?;
    obs.wait_for_level(ORIGINAL_DB, Duration::from_secs(2))
        .await?;
    link.disconnect().await;
    Ok(())
}
