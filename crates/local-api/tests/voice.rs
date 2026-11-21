//! Voice playback v1 qua HTTP thật: auth/key/status mapping, WAV/manifest headers và ACK boundary.
use live_quiz_domain::{RoundId, SessionId};
use live_quiz_local_api::voice::*;
use live_quiz_local_api::*;
use std::{
    collections::HashMap,
    net::SocketAddr,
    path::Path,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
    sync::oneshot,
};
type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

const GOLDEN_WAV: &[u8] =
    include_bytes!("../../../contracts/fixtures/scenarios/voice-playback/short.wav");
const OVERLAY_TOKEN: &str = "overlay-token";

struct FakeAuth;
impl OverlayAuthenticator for FakeAuth {
    fn authenticate_overlay(&self, bearer: &str) -> Result<OverlayClientId, OverlayAuthRejection> {
        match bearer {
            OVERLAY_TOKEN => {
                OverlayClientId::new("overlay-1").map_err(|_| OverlayAuthRejection::Unauthenticated)
            }
            "control-token" => Err(OverlayAuthRejection::WrongRole),
            _ => Err(OverlayAuthRejection::Unauthenticated),
        }
    }
}

struct FakeArtifacts(HashMap<String, ArtifactLookup>);
impl VoiceArtifactSource for FakeArtifacts {
    fn lookup(&self, job: &VoiceJobId, _client: &OverlayClientId) -> ArtifactLookup {
        self.0
            .get(job.as_str())
            .cloned()
            .unwrap_or(ArtifactLookup::Unknown)
    }
}

#[derive(Default)]
struct FakeSink {
    received: Mutex<Vec<VoicePlaybackAck>>,
    unavailable: AtomicBool,
}
impl PlaybackAckSink for FakeSink {
    fn submit(&self, ack: VoicePlaybackAck) -> Result<(), AckSinkUnavailable> {
        if self.unavailable.load(Ordering::SeqCst) {
            return Err(AckSinkUnavailable);
        }
        self.received
            .lock()
            .map_err(|_| AckSinkUnavailable)?
            .push(ack);
        Ok(())
    }
}
impl FakeSink {
    fn count(&self) -> usize {
        self.received.lock().map(|acks| acks.len()).unwrap_or(0)
    }
}

fn ready(job: &str) -> TestResult<ArtifactLookup> {
    Ok(ArtifactLookup::Ready(ReadyVoiceArtifact::from_wav(
        &SessionId::new("session-1")?,
        &RoundId::new("round-1")?,
        VoiceJobId::new(job)?,
        GOLDEN_WAV.to_vec(),
    )?))
}

fn key(job: &str) -> TestResult<String> {
    Ok(VoiceJobId::new(job)?.job_key())
}

struct Reply {
    head: String,
    body: Vec<u8>,
}
impl Reply {
    fn status(&self) -> &str {
        self.head.get(9..12).unwrap_or("")
    }
    fn has_header(&self, line: &str) -> bool {
        self.head
            .lines()
            .any(|header| header.eq_ignore_ascii_case(line))
    }
}

async fn send(
    address: SocketAddr,
    method: &str,
    path: &str,
    headers: &str,
    body: &[u8],
) -> TestResult<Reply> {
    let mut stream = TcpStream::connect(address).await?;
    let mut request = format!(
        "{method} {path} HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n{headers}Content-Length: {}\r\n\r\n",
        body.len()
    )
    .into_bytes();
    request.extend_from_slice(body);
    stream.write_all(&request).await?;
    let mut raw = Vec::new();
    tokio::time::timeout(
        Duration::from_secs(3),
        stream.take(2_000_000).read_to_end(&mut raw),
    )
    .await??;
    let split = raw
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .ok_or("no header terminator")?;
    Ok(Reply {
        head: String::from_utf8(raw[..split].to_vec())?,
        body: raw[split + 4..].to_vec(),
    })
}

fn bearer(token: &str) -> String {
    format!("Authorization: Bearer {token}\r\n")
}

struct Server {
    address: SocketAddr,
    stop: oneshot::Sender<()>,
    serving: tokio::task::JoinHandle<Result<(), BootstrapError>>,
}
impl Server {
    async fn shutdown(self) -> TestResult {
        self.stop.send(()).map_err(|_| "shutdown")?;
        self.serving.await??;
        Ok(())
    }
}

async fn start(root: &Path, voice: Option<VoicePlayback>) -> TestResult<Server> {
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
        services: RuntimeServices {
            voice,
            ..Default::default()
        },
    })
    .await?;
    let address = server.address();
    let (stop, receiver) = oneshot::channel();
    let serving = tokio::spawn(server.serve(async {
        let _ = receiver.await;
    }));
    Ok(Server {
        address,
        stop,
        serving,
    })
}

async fn configured(root: &Path) -> TestResult<(Server, Arc<FakeSink>)> {
    let artifacts = FakeArtifacts(HashMap::from([
        ("voice-1".to_owned(), ready("voice-1")?),
        ("giọng/一?job".to_owned(), ready("giọng/一?job")?),
        ("mismatch".to_owned(), ready("voice-1")?),
        ("pending".to_owned(), ArtifactLookup::NotReady),
        ("expired".to_owned(), ArtifactLookup::Gone),
        ("foreign".to_owned(), ArtifactLookup::NotOwner),
        ("stopped".to_owned(), ArtifactLookup::Unavailable),
    ]));
    let sink = Arc::new(FakeSink::default());
    let voice = VoicePlayback::new(Arc::new(FakeAuth), Arc::new(artifacts), sink.clone());
    Ok((start(root, Some(voice)).await?, sink))
}

#[tokio::test]
async fn unconfigured_voice_routes_fail_closed() -> TestResult {
    let directory = tempfile::tempdir()?;
    let server = start(directory.path(), None).await?;
    let job = key("voice-1")?;
    let auth = bearer(OVERLAY_TOKEN);
    for (method, path) in [
        ("GET", format!("/voice/{job}")),
        ("HEAD", format!("/voice/{job}")),
        ("GET", format!("/voice/{job}/manifest")),
        ("POST", format!("/voice/{job}/ack")),
    ] {
        let reply = send(server.address, method, &path, &auth, b"").await?;
        assert_eq!(reply.status(), "503", "{method} {path}");
    }
    server.shutdown().await
}

#[tokio::test]
async fn ready_wav_and_manifest_are_served_with_contract_headers() -> TestResult {
    let directory = tempfile::tempdir()?;
    let (server, _) = configured(directory.path()).await?;
    let auth = bearer(OVERLAY_TOKEN);
    for job in ["voice-1", "giọng/一?job"] {
        let path = format!("/voice/{}", key(job)?);
        let wav = send(
            server.address,
            "GET",
            &path,
            &format!("{auth}Range: bytes=0-9\r\n"),
            b"",
        )
        .await?;
        assert_eq!(wav.status(), "200", "{job}");
        assert_eq!(wav.body, GOLDEN_WAV);
        for header in [
            "content-type: audio/wav",
            "content-length: 524",
            "cache-control: no-store",
            "x-content-type-options: nosniff",
        ] {
            assert!(wav.has_header(header), "{header}");
        }
        let head = send(server.address, "HEAD", &path, &auth, b"").await?;
        assert_eq!(head.status(), "200");
        assert!(head.has_header("content-length: 524"));
        assert!(head.body.is_empty());
        let manifest = send(
            server.address,
            "GET",
            &format!("{path}/manifest"),
            &auth,
            b"",
        )
        .await?;
        assert_eq!(manifest.status(), "200");
        assert!(manifest.has_header("content-type: application/json"));
        let parsed: serde_json::Value = serde_json::from_slice(&manifest.body)?;
        assert_eq!(parsed["voice_job_id"], job);
        assert_eq!(parsed["byte_length"], 524);
    }
    server.shutdown().await
}

#[tokio::test]
async fn auth_key_and_producer_states_map_to_contract_statuses() -> TestResult {
    let directory = tempfile::tempdir()?;
    let (server, _) = configured(directory.path()).await?;
    let voice = key("voice-1")?;
    let path = format!("/voice/{voice}");
    for (headers, status) in [
        (String::new(), "401"),
        (bearer("wrong"), "401"),
        ("Authorization: Basic b3ZlcmxheQ\r\n".to_owned(), "401"),
        (bearer("control-token"), "403"),
    ] {
        let reply = send(server.address, "GET", &path, &headers, b"").await?;
        assert_eq!(reply.status(), status, "{headers}");
    }
    let auth = bearer(OVERLAY_TOKEN);
    for (job_path, status) in [
        ("/voice/A".to_owned(), "400"),
        ("/voice/dm9pY2UtMQ==".to_owned(), "400"),
        (format!("/voice/{}", voice.replace('d', "%64")), "400"),
        (format!("/voice/{}", key("unknown")?), "404"),
        (format!("/voice/{}", key("pending")?), "409"),
        (format!("/voice/{}", key("expired")?), "410"),
        (format!("/voice/{}", key("foreign")?), "403"),
        (format!("/voice/{}", key("stopped")?), "503"),
        (format!("/voice/{}", key("mismatch")?), "503"),
        (format!("/voice/{}/manifest", key("pending")?), "409"),
    ] {
        let reply = send(server.address, "GET", &job_path, &auth, b"").await?;
        assert_eq!(reply.status(), status, "{job_path}");
    }
    server.shutdown().await
}

fn ack_body(event_type: &str, elapsed: u32, extra: &str) -> Vec<u8> {
    format!(
        r#"{{"schema_version":1,"event_id":"ack-1","event_type":"{event_type}","session_id":"session-1","round_id":"round-1","voice_job_id":"voice-1","client_id":"overlay-1","occurred_at":"2026-11-19T10:00:00Z","playback_elapsed_ms":{elapsed}{extra}}}"#
    )
    .into_bytes()
}

#[tokio::test]
async fn ack_boundary_dedups_rejects_conflicts_and_retries_after_unavailable_sink() -> TestResult {
    let directory = tempfile::tempdir()?;
    let (server, sink) = configured(directory.path()).await?;
    let path = format!("/voice/{}/ack", key("voice-1")?);
    let json = format!(
        "{}Content-Type: application/json\r\n",
        bearer(OVERLAY_TOKEN)
    );
    let started = ack_body("playback_started", 0, "");

    sink.unavailable.store(true, Ordering::SeqCst);
    let reply = send(server.address, "POST", &path, &json, &started).await?;
    assert_eq!(reply.status(), "503");
    sink.unavailable.store(false, Ordering::SeqCst);
    // Retry cùng event_id sau 503 không bị coi là duplicate đã nhận.
    for _ in 0..2 {
        let reply = send(server.address, "POST", &path, &json, &started).await?;
        assert_eq!(reply.status(), "204");
        assert!(reply.body.is_empty());
    }
    assert_eq!(sink.count(), 1);

    let conflict = ack_body("playback_completed", 10, "");
    let wrong_job = format!("/voice/{}/ack", key("other")?);
    let other_client = String::from_utf8(started.clone())?.replace("overlay-1", "overlay-2");
    let oversized = [ack_body("playback_completed", 10, ""), vec![b' '; 4096]].concat();
    for (route, headers, body, status) in [
        (path.as_str(), json.clone(), conflict, "409"),
        (path.as_str(), bearer(OVERLAY_TOKEN), started.clone(), "415"),
        (
            path.as_str(),
            format!("{}Content-Type: text/plain\r\n", bearer(OVERLAY_TOKEN)),
            started.clone(),
            "415",
        ),
        (path.as_str(), json.clone(), oversized, "413"),
        (path.as_str(), json.clone(), b"{".to_vec(), "400"),
        (
            path.as_str(),
            json.clone(),
            ack_body("playback_started", 5, ""),
            "400",
        ),
        (wrong_job.as_str(), json.clone(), started.clone(), "400"),
        (
            path.as_str(),
            json.clone(),
            other_client.into_bytes(),
            "403",
        ),
        (path.as_str(), String::new(), started.clone(), "401"),
    ] {
        let reply = send(server.address, "POST", route, &headers, &body).await?;
        assert_eq!(reply.status(), status, "{route} {headers}");
    }
    // Failure trước started là hợp lệ ở boundary; owner quyết định có transition hay không.
    let failed = String::from_utf8(ack_body(
        "playback_failed",
        0,
        r#","failure_code":"autoplay_blocked""#,
    ))?
    .replace("ack-1", "ack-2");
    let reply = send(server.address, "POST", &path, &json, failed.as_bytes()).await?;
    assert_eq!(reply.status(), "204");
    assert_eq!(sink.count(), 2);
    server.shutdown().await
}

#[tokio::test]
async fn local_auth_tokens_gate_voice_by_role_rotation_and_revocation() -> TestResult {
    use live_quiz_local_api::auth::LocalAuth;
    let directory = tempfile::tempdir()?;
    let (auth, control) = LocalAuth::generate()?;
    let client = OverlayClientId::new("overlay-1")?;
    let overlay = auth.issue_overlay(client.clone())?;
    let artifacts = FakeArtifacts(HashMap::from([("voice-1".to_owned(), ready("voice-1")?)]));
    let voice = VoicePlayback::new(
        Arc::new(auth.clone()),
        Arc::new(artifacts),
        Arc::new(FakeSink::default()),
    );
    let server = start(directory.path(), Some(voice)).await?;
    let path = format!("/voice/{}", key("voice-1")?);
    let status = |token: String| {
        let path = path.clone();
        async move {
            send(server.address, "GET", &path, &bearer(&token), b"")
                .await
                .map(|reply| reply.status().to_owned())
        }
    };
    assert_eq!(status(overlay.expose().to_owned()).await?, "200");
    assert_eq!(status(control.expose().to_owned()).await?, "403");
    // Token không bao giờ được chấp nhận qua query cho HTTP media.
    let query = format!("{path}?token={}", overlay.expose());
    assert_eq!(
        send(server.address, "GET", &query, "", b"").await?.status(),
        "401"
    );
    let rotated = auth.issue_overlay(client.clone())?;
    assert_eq!(status(overlay.expose().to_owned()).await?, "401");
    assert_eq!(status(rotated.expose().to_owned()).await?, "200");
    assert!(auth.revoke_overlay(&client));
    assert_eq!(status(rotated.expose().to_owned()).await?, "401");
    server.shutdown().await
}
