use super::*;
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use tokio::net::TcpListener;
use tokio_tungstenite::{accept_async, tungstenite::Message};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;
type Volumes = Arc<Mutex<HashMap<String, f64>>>;

const DUCKED: f64 = -25.0;

struct MockObs {
    port: u16,
    volumes: Volumes,
    /// Bumped to drop every open connection.
    kill: watch::Sender<u32>,
    /// While false, new connections are refused.
    accepting: Arc<AtomicBool>,
}

impl MockObs {
    /// OBS goes away: open connections drop and new ones are refused.
    fn go_away(&self) {
        self.accepting.store(false, Ordering::SeqCst);
        self.kill.send_modify(|generation| *generation += 1);
    }

    fn come_back(&self) {
        self.accepting.store(true, Ordering::SeqCst);
    }

    fn volume(&self, input: &str) -> Option<f64> {
        self.volumes
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(input)
            .copied()
    }
}

async fn mock_obs(music: f64) -> TestResult<MockObs> {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let port = listener.local_addr()?.port();
    let volumes: Volumes = Arc::new(Mutex::new(HashMap::from([("Music".to_owned(), music)])));
    let (kill, killed) = watch::channel(0_u32);
    let accepting = Arc::new(AtomicBool::new(true));
    let (shared, gate) = (volumes.clone(), accepting.clone());
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            if !gate.load(Ordering::SeqCst) {
                continue; // Dropping the stream refuses the connection.
            }
            let (volumes, mut killed) = (shared.clone(), killed.clone());
            // Only a kill after this point may end this connection.
            killed.borrow_and_update();
            tokio::spawn(async move {
                tokio::select! {
                    _ = serve(stream, volumes) => {}
                    _ = killed.changed() => {}
                }
            });
        }
    });
    Ok(MockObs {
        port,
        volumes,
        kill,
        accepting,
    })
}

async fn serve(stream: tokio::net::TcpStream, volumes: Volumes) -> TestResult {
    let mut socket = accept_async(stream).await?;
    let hello = json!({ "op": 0, "d": { "obsWebSocketVersion": "5.5.0", "rpcVersion": 1 } });
    socket.send(Message::text(hello.to_string())).await?;
    socket.next().await; // Identify
    socket
        .send(Message::text(json!({ "op": 2, "d": {} }).to_string()))
        .await?;
    while let Some(Ok(Message::Text(text))) = socket.next().await {
        let request: Value = serde_json::from_str(text.as_str())?;
        let body = &request["d"];
        let data = &body["requestData"];
        let name = data["inputName"].as_str().unwrap_or_default().to_owned();
        let (result, code, response) = answer(&volumes, body, data, name);
        let reply = json!({ "op": 7, "d": {
            "requestType": body["requestType"], "requestId": body["requestId"],
            "requestStatus": { "result": result, "code": code }, "responseData": response,
        } });
        socket.send(Message::text(reply.to_string())).await?;
    }
    Ok(())
}

fn answer(volumes: &Volumes, body: &Value, data: &Value, name: String) -> (bool, u16, Value) {
    let mut volumes = volumes.lock().unwrap_or_else(PoisonError::into_inner);
    match body["requestType"].as_str().unwrap_or_default() {
        "GetVersion" => (
            true,
            100,
            json!({ "obsVersion": "31.0.0", "obsWebSocketVersion": "5.5.0" }),
        ),
        "GetInputVolume" => match volumes.get(&name) {
            Some(db) => (true, 100, json!({ "inputVolumeDb": db })),
            None => (false, 600, Value::Null),
        },
        "SetInputVolume" if volumes.contains_key(&name) => {
            volumes.insert(name, data["inputVolumeDb"].as_f64().unwrap_or_default());
            (true, 100, Value::Null)
        }
        _ => (false, 600, Value::Null),
    }
}

fn settings(port: u16) -> TestResult<ObsSettings> {
    Ok(ObsSettings::new(port, "Music", DUCKED)?)
}

async fn eventually(mut condition: impl FnMut() -> bool) -> bool {
    for _ in 0..150 {
        if condition() {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    false
}

fn link(directory: &tempfile::TempDir) -> (ObsLink, watch::Sender<bool>) {
    link_with(directory, ReconnectPolicy::default())
}

fn link_with(
    directory: &tempfile::TempDir,
    policy: ReconnectPolicy,
) -> (ObsLink, watch::Sender<bool>) {
    let (announcing, receiver) = watch::channel(false);
    (
        ObsLink::with_policy(journal_path(directory.path()), receiver, policy),
        announcing,
    )
}

/// Reconnecting in tens of milliseconds, so tests do not wait for real backoff.
const FAST: ReconnectPolicy = ReconnectPolicy {
    first_delay: Duration::from_millis(30),
    max_delay: Duration::from_millis(120),
    heartbeat: Duration::from_millis(40),
};

/// Never reconnects within a test: the link must stay lost so its state can be inspected.
const NEVER: ReconnectPolicy = ReconnectPolicy {
    first_delay: Duration::from_secs(3600),
    max_delay: Duration::from_secs(3600),
    heartbeat: Duration::from_secs(3600),
};

#[tokio::test]
async fn follows_the_announcing_signal_by_ducking_then_restoring() -> TestResult {
    let (directory, obs) = (tempfile::tempdir()?, mock_obs(-8.0).await?);
    let (link, announcing) = link(&directory);
    let status = link.connect(&settings(obs.port)?, None).await?;
    assert!(status.is_connected);
    assert_eq!(status.obs_version.as_deref(), Some("31.0.0"));
    assert_eq!(status.music_input.as_deref(), Some("Music"));

    announcing.send(true)?;
    assert!(eventually(|| obs.volume("Music") == Some(DUCKED)).await);
    announcing.send(false)?;
    assert!(eventually(|| obs.volume("Music") == Some(-8.0)).await);
    assert!(!journal_path(directory.path()).exists());
    assert!(!link.status().restore_pending);
    Ok(())
}

#[tokio::test]
async fn connecting_in_the_middle_of_an_announcement_ducks_at_once() -> TestResult {
    let (directory, obs) = (tempfile::tempdir()?, mock_obs(-8.0).await?);
    let (link, announcing) = link(&directory);
    announcing.send(true)?;
    link.connect(&settings(obs.port)?, None).await?;
    assert!(eventually(|| obs.volume("Music") == Some(DUCKED)).await);
    Ok(())
}

#[tokio::test]
async fn an_unknown_music_input_is_refused_before_anything_is_lowered() -> TestResult {
    let (directory, obs) = (tempfile::tempdir()?, mock_obs(-8.0).await?);
    let (link, _announcing) = link(&directory);
    let wrong = ObsSettings::new(obs.port, "No such input", DUCKED)?;
    assert_eq!(
        link.connect(&wrong, None).await,
        Err(ObsLinkError::InputNotFound)
    );
    assert!(!link.status().is_connected);
    Ok(())
}

#[tokio::test]
async fn an_obs_that_is_not_running_is_reported_without_a_connection() -> TestResult {
    let directory = tempfile::tempdir()?;
    let port = {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        listener.local_addr()?.port()
    };
    let (link, _announcing) = link(&directory);
    assert_eq!(
        link.connect(&settings(port)?, None).await,
        Err(ObsLinkError::Obs(ObsError::Unreachable))
    );
    assert!(!link.status().is_connected);
    Ok(())
}

#[tokio::test]
async fn connecting_repairs_a_level_that_a_crash_left_lowered() -> TestResult {
    let (directory, obs) = (tempfile::tempdir()?, mock_obs(DUCKED).await?);
    std::fs::write(
        journal_path(directory.path()),
        r#"{"input":"Music","original_db":-8.0}"#,
    )?;
    let (link, _announcing) = link(&directory);
    let status = link.connect(&settings(obs.port)?, None).await?;
    assert_eq!(obs.volume("Music"), Some(-8.0));
    assert!(!status.restore_pending);
    assert!(!journal_path(directory.path()).exists());
    Ok(())
}

#[tokio::test]
async fn disconnecting_while_ducked_restores_the_music() -> TestResult {
    let (directory, obs) = (tempfile::tempdir()?, mock_obs(-8.0).await?);
    let (link, announcing) = link(&directory);
    link.connect(&settings(obs.port)?, None).await?;
    announcing.send(true)?;
    assert!(eventually(|| obs.volume("Music") == Some(DUCKED)).await);
    let status = link.disconnect().await;
    assert!(!status.is_connected);
    assert!(!status.restore_pending);
    assert_eq!(obs.volume("Music"), Some(-8.0));
    Ok(())
}

#[tokio::test]
async fn losing_obs_while_ducked_keeps_the_journal_and_a_later_run_repairs_it() -> TestResult {
    let (directory, obs) = (tempfile::tempdir()?, mock_obs(-8.0).await?);
    let (link, announcing) = link_with(&directory, NEVER);
    link.connect(&settings(obs.port)?, None).await?;
    announcing.send(true)?;
    assert!(eventually(|| obs.volume("Music") == Some(DUCKED)).await);

    // OBS goes away mid-announcement, then the announcement ends.
    obs.go_away();
    announcing.send(false)?;
    assert!(eventually(|| !link.status().is_connected).await);
    let status = link.status();
    assert!(status.is_reconnecting);
    assert!(status.restore_pending);
    assert!(status.error_code.is_some());
    assert!(journal_path(directory.path()).exists());

    // Studio is restarted later against an OBS that still has the lowered level.
    let revived = mock_obs(DUCKED).await?;
    let repaired = recover_pending_duck(
        journal_path(directory.path()),
        &settings(revived.port)?,
        None,
    )
    .await?;
    assert!(repaired);
    assert_eq!(revived.volume("Music"), Some(-8.0));
    assert!(!journal_path(directory.path()).exists());
    Ok(())
}

#[tokio::test]
async fn reconnects_by_itself_after_obs_restarts_and_keeps_ducking() -> TestResult {
    let (directory, obs) = (tempfile::tempdir()?, mock_obs(-8.0).await?);
    let (link, announcing) = link_with(&directory, FAST);
    link.connect(&settings(obs.port)?, None).await?;

    obs.go_away();
    assert!(eventually(|| link.status().is_reconnecting).await);
    let lost = link.status();
    assert!(!lost.is_connected);
    assert!(lost.error_code.is_some());

    obs.come_back();
    assert!(eventually(|| link.status().is_connected).await);
    let back = link.status();
    assert!(!back.is_reconnecting);
    assert_eq!(back.error_code, None);

    announcing.send(true)?;
    assert!(eventually(|| obs.volume("Music") == Some(DUCKED)).await);
    announcing.send(false)?;
    assert!(eventually(|| obs.volume("Music") == Some(-8.0)).await);
    Ok(())
}

#[tokio::test]
async fn an_announcement_that_ended_while_obs_was_gone_is_restored_on_reconnect() -> TestResult {
    let (directory, obs) = (tempfile::tempdir()?, mock_obs(-8.0).await?);
    let (link, announcing) = link_with(&directory, FAST);
    link.connect(&settings(obs.port)?, None).await?;
    announcing.send(true)?;
    assert!(eventually(|| obs.volume("Music") == Some(DUCKED)).await);

    obs.go_away();
    announcing.send(false)?;
    assert!(eventually(|| link.status().is_reconnecting).await);
    assert!(link.status().restore_pending);
    assert!(journal_path(directory.path()).exists());

    obs.come_back();
    assert!(eventually(|| link.status().is_connected).await);
    assert!(eventually(|| obs.volume("Music") == Some(-8.0)).await);
    assert!(!link.status().restore_pending);
    assert!(!journal_path(directory.path()).exists());
    Ok(())
}

#[tokio::test]
async fn an_idle_dead_connection_is_noticed_by_the_heartbeat() -> TestResult {
    let (directory, obs) = (tempfile::tempdir()?, mock_obs(-8.0).await?);
    let (link, _announcing) = link_with(&directory, FAST);
    link.connect(&settings(obs.port)?, None).await?;
    // Nothing is announcing and nothing asks OBS for anything.
    obs.go_away();
    assert!(eventually(|| link.status().is_reconnecting).await);
    Ok(())
}

#[tokio::test]
async fn disconnecting_stops_the_reconnecting_for_good() -> TestResult {
    let (directory, obs) = (tempfile::tempdir()?, mock_obs(-8.0).await?);
    let (link, _announcing) = link_with(&directory, FAST);
    link.connect(&settings(obs.port)?, None).await?;
    obs.go_away();
    assert!(eventually(|| link.status().is_reconnecting).await);

    let status = link.disconnect().await;
    assert!(!status.is_reconnecting);
    assert!(!status.is_connected);

    obs.come_back();
    tokio::time::sleep(Duration::from_millis(400)).await;
    let later = link.status();
    assert!(!later.is_connected && !later.is_reconnecting);
    Ok(())
}

#[tokio::test]
async fn a_failing_first_connection_is_reported_not_retried_in_the_background() -> TestResult {
    let directory = tempfile::tempdir()?;
    let port = {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        listener.local_addr()?.port()
    };
    let (link, _announcing) = link_with(&directory, FAST);
    assert_eq!(
        link.connect(&settings(port)?, None).await,
        Err(ObsLinkError::Obs(ObsError::Unreachable))
    );
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert!(!link.status().is_reconnecting);
    Ok(())
}

#[tokio::test]
async fn recovery_does_not_touch_obs_when_nothing_was_lowered() -> TestResult {
    let directory = tempfile::tempdir()?;
    // Nothing listens on this port: any connection attempt would fail.
    let repaired = recover_pending_duck(
        journal_path(directory.path()),
        &ObsSettings::new(1, "Music", DUCKED)?,
        None,
    )
    .await?;
    assert!(!repaired);
    Ok(())
}

#[tokio::test]
async fn unattended_recovery_never_touches_an_input_other_than_the_music_bed() -> TestResult {
    let (directory, obs) = (tempfile::tempdir()?, mock_obs(DUCKED).await?);
    obs.volumes
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert("Microphone".into(), -3.0);
    // A journal edited to point at the microphone must not be applied at startup.
    std::fs::write(
        journal_path(directory.path()),
        r#"{"input":"Microphone","original_db":26.0}"#,
    )?;
    let result =
        recover_pending_duck(journal_path(directory.path()), &settings(obs.port)?, None).await;
    assert_eq!(result, Err(ObsLinkError::Journal));
    assert_eq!(obs.volume("Microphone"), Some(-3.0));
    assert_eq!(obs.volume("Music"), Some(DUCKED));
    Ok(())
}

#[tokio::test]
async fn a_torn_journal_does_not_block_connecting() -> TestResult {
    let (directory, obs) = (tempfile::tempdir()?, mock_obs(-8.0).await?);
    std::fs::write(journal_path(directory.path()), "")?;
    let (link, _announcing) = link(&directory);
    assert!(link.connect(&settings(obs.port)?, None).await?.is_connected);
    Ok(())
}

#[test]
fn status_serialises_without_secrets() -> TestResult {
    let status = ObsStatus {
        is_connected: true,
        is_reconnecting: false,
        obs_version: Some("31.0.0".into()),
        music_input: Some("Music".into()),
        error_code: None,
        restore_pending: false,
    };
    let text = serde_json::to_string(&status)?;
    assert!(!text.contains("password"));
    assert!(text.contains("\"is_connected\":true"));
    Ok(())
}
