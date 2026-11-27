#[path = "../../../../crates/local-api/tests/support/mod.rs"]
mod support;

use futures_util::{SinkExt, StreamExt};
use live_quiz_studio_runtime::preflight::{CheckStatus, PreflightReport, VoiceAvailability};
use live_quiz_studio_runtime::{RuntimeConfig, RuntimeError, StudioRuntime};
use std::{path::Path, time::Duration};
use tokio::time::timeout;
use tokio_tungstenite::{connect_async, tungstenite::Message};

fn config(root: &Path) -> RuntimeConfig {
    RuntimeConfig {
        data_dir: root.to_owned(),
        overlay_dist: root.join("overlay"),
        preferred_port: None,
    }
}

#[tokio::test]
async fn failed_start_releases_lease_and_leaves_database_untouched() -> support::TestResult {
    let folder = tempfile::tempdir()?;
    let root = folder.path();
    assert!(matches!(
        StudioRuntime::start(config(root)).await,
        Err(RuntimeError::Operation {
            name: "load Overlay bundle",
            ..
        })
    ));
    assert!(!root.join("local.sqlite").exists());
    support::overlay_assets(root)?;
    StudioRuntime::start(config(root)).await?.shutdown().await?;
    Ok(())
}

#[tokio::test]
async fn rejects_second_runtime_until_owner_shuts_down() -> support::TestResult {
    let folder = tempfile::tempdir()?;
    let root = folder.path();
    support::overlay_assets(root)?;
    let runtime = StudioRuntime::start(config(root)).await?;
    assert!(matches!(
        StudioRuntime::start(config(root)).await,
        Err(RuntimeError::AlreadyRunning)
    ));
    let client = reqwest::Client::builder().no_proxy().build()?;
    let health = client
        .get(format!("http://{}/health", runtime.address()))
        .send()
        .await?;
    assert_eq!(health.status(), 200);
    let preflight = runtime.preflight();
    assert_eq!(preflight.connector, CheckStatus::Blocker);
    assert_eq!(preflight.game_pack, CheckStatus::Blocker);
    assert_eq!(preflight.voice, VoiceAvailability::FallbackOnly);
    assert!(!preflight.can_start());
    let readiness = client
        .get(format!("http://{}/ready", runtime.address()))
        .send()
        .await?;
    assert_eq!(readiness.status(), 503);
    runtime.shutdown().await?;
    assert_eq!(std::fs::metadata(root.join("local-api.lock"))?.len(), 0);
    StudioRuntime::start(config(root)).await?.shutdown().await?;
    Ok(())
}

#[tokio::test]
async fn shutdown_disconnects_an_open_control_websocket() -> support::TestResult {
    let folder = tempfile::tempdir()?;
    support::overlay_assets(folder.path())?;
    let runtime = StudioRuntime::start(config(folder.path())).await?;
    let url = format!(
        "ws://{}/ws/control?token={}",
        runtime.address(),
        runtime.control_token().expose()
    );
    let (mut socket, _) = connect_async(url).await?;
    socket
        .send(Message::Text(
            r#"{"schema_version":1,"message_type":"hello"}"#.into(),
        ))
        .await?;
    let initial = timeout(Duration::from_secs(3), socket.next())
        .await?
        .ok_or("missing snapshot")??;
    assert!(initial.is_text());
    timeout(Duration::from_secs(3), runtime.shutdown()).await??;
    let closed = timeout(Duration::from_secs(3), socket.next())
        .await?
        .ok_or("missing close frame")??;
    assert!(closed.is_close());
    Ok(())
}

#[tokio::test]
async fn graceful_exit_preserves_session_for_restart_and_rotates_control_token()
-> support::TestResult {
    let folder = tempfile::tempdir()?;
    let root = folder.path();
    support::overlay_assets(root)?;
    drop(support::seeded_database(root)?);
    let mut runtime = StudioRuntime::start(config(root)).await?;
    let client = reqwest::Client::builder().no_proxy().build()?;
    let token = runtime.control_token().expose().to_owned();
    let command = support::start_session("studio-test-session");
    let submit = |runtime: &StudioRuntime, token: &str| {
        client
            .post(format!("http://{}/control/commands", runtime.address()))
            .bearer_auth(token)
            .header("Content-Type", "application/json")
            .body(command.to_string())
            .send()
    };
    for (connector, pack) in [(false, true), (true, false)] {
        runtime.update_preflight(PreflightReport::evaluate(
            connector,
            pack,
            VoiceAvailability::FallbackOnly,
            false,
        ));
        assert_eq!(submit(&runtime, &token).await?.status(), 503);
    }
    runtime.update_preflight(PreflightReport::evaluate(
        true,
        true,
        VoiceAvailability::FallbackOnly,
        false,
    ));
    let ready = client
        .get(format!("http://{}/ready", runtime.address()))
        .send()
        .await?;
    assert_eq!(ready.status(), 200);
    let response = submit(&runtime, &token).await?.error_for_status()?;
    let reply: serde_json::Value = serde_json::from_str(&response.text().await?)?;
    assert_eq!(reply["outcome"], "accepted");
    runtime.update_preflight(PreflightReport::evaluate(
        false,
        true,
        VoiceAvailability::FallbackOnly,
        false,
    ));
    let duplicate = submit(&runtime, &token).await?.error_for_status()?;
    let reply: serde_json::Value = serde_json::from_str(&duplicate.text().await?)?;
    assert_eq!(reply["outcome"], "duplicate");
    // Remove the automatic snapshot in this temporary store, keeping the session journal.
    let database = rusqlite::Connection::open(root.join("local.sqlite"))?;
    assert_eq!(database.execute("DELETE FROM runtime_snapshots", [])?, 1);
    drop(database);
    runtime.shutdown().await?;

    let (engine, recovery) = live_quiz_game_engine::SessionEngine::restore(
        live_quiz_persistence_sqlite::LocalDatabase::open(root.join("local.sqlite"))?,
    )?;
    assert!(
        recovery
            .and_then(|report| report.selected_snapshot)
            .is_some()
    );
    let session = engine
        .session_view()
        .ok_or("session missing after shutdown")?;
    assert_eq!(session.session_id.as_str(), "studio-test-session");
    drop(engine);

    let restarted = StudioRuntime::start(config(root)).await?;
    let response = submit(&restarted, &token).await?;
    assert_eq!(response.status(), 401);
    assert!(!restarted.preflight().can_start());
    let replay = submit(&restarted, restarted.control_token().expose())
        .await?
        .error_for_status()?;
    let reply: serde_json::Value = serde_json::from_str(&replay.text().await?)?;
    assert_eq!(reply["outcome"], "duplicate");
    assert_eq!(reply["original_outcome"], "accepted");
    restarted.shutdown().await?;
    Ok(())
}
