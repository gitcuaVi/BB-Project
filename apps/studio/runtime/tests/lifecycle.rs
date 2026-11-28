#[path = "../../../../crates/local-api/tests/support/mod.rs"]
mod support;

use futures_util::{SinkExt, StreamExt};
use live_quiz_studio_runtime::browser_source::BrowserSourceStatus;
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
async fn browser_source_url_reuses_an_overlay_only_grant_and_expires_after_restart()
-> support::TestResult {
    let folder = tempfile::tempdir()?;
    support::overlay_assets(folder.path())?;
    let mut runtime = StudioRuntime::start(config(folder.path())).await?;
    let diagnostics = reqwest::Url::parse(&runtime.obs_diagnostics_url())?;
    assert_eq!(diagnostics.port(), Some(runtime.address().port()));
    assert_eq!(diagnostics.path(), "/overlay/obs-diagnostics.html");
    assert!(diagnostics.query().is_none());
    let issued = runtime.browser_source_url()?;
    let url = reqwest::Url::parse(issued.expose())?;
    let token = url
        .query_pairs()
        .find(|(name, _)| name == "token")
        .ok_or("overlay grant missing")?
        .1
        .into_owned();
    assert!(!format!("{issued:?}").contains(&token));
    assert_eq!(url.scheme(), "http");
    assert_eq!(url.host_str(), Some("127.0.0.1"));
    assert_eq!(url.port(), Some(runtime.address().port()));
    assert_eq!(url.path(), "/overlay/");
    assert!(
        url.query_pairs()
            .any(|(name, value)| name == "client" && value == "obs-main")
    );
    assert!(runtime.browser_source_url()?.expose() == url.as_str());

    let ws_url = |address| format!("ws://{address}/ws/overlay?token={token}");
    let (mut socket, response) = connect_async(ws_url(runtime.address())).await?;
    assert_eq!(response.status(), 101);
    socket.close(None).await?;
    let web = reqwest::Client::builder().no_proxy().build()?;
    let response = web
        .post(format!("http://{}/control/commands", runtime.address()))
        .bearer_auth(&token)
        .header("Content-Type", "application/json")
        .body(support::start_session("obs-overlay-cannot-control").to_string())
        .send()
        .await?;
    assert_eq!(response.status(), 403);
    runtime.shutdown().await?;

    let mut restarted = StudioRuntime::start(config(folder.path())).await?;
    assert!(matches!(
        connect_async(ws_url(restarted.address())).await,
        Err(tokio_tungstenite::tungstenite::Error::Http(response)) if response.status() == 401
    ));
    assert!(!restarted.browser_source_url()?.expose().contains(&token));
    restarted.shutdown().await?;
    Ok(())
}

#[tokio::test]
async fn browser_source_status_tracks_only_ready_obs_sockets_until_the_last_disconnect()
-> support::TestResult {
    use live_quiz_local_api::voice::OverlayClientId;
    let folder = tempfile::tempdir()?;
    support::overlay_assets(folder.path())?;
    let mut runtime = StudioRuntime::start(config(folder.path())).await?;
    assert_eq!(
        runtime.browser_source_status(),
        BrowserSourceStatus::AwaitingUrl
    );
    let url = reqwest::Url::parse(runtime.browser_source_url()?.expose())?;
    let obs_token = url
        .query_pairs()
        .find(|(name, _)| name == "token")
        .ok_or("overlay grant missing")?
        .1
        .into_owned();
    let other_token = runtime.issue_overlay(OverlayClientId::new("other-overlay")?)?;
    let socket_url = |token: &str| format!("ws://{}/ws/overlay?token={token}", runtime.address());
    let (mut other, _) = connect_async(socket_url(other_token.expose())).await?;
    let hello = Message::Text(r#"{"schema_version":1,"message_type":"hello"}"#.into());
    other.send(hello.clone()).await?;
    assert!(
        timeout(Duration::from_secs(3), other.next())
            .await?
            .ok_or("missing overlay state")??
            .is_text()
    );
    assert_eq!(
        runtime.browser_source_status(),
        BrowserSourceStatus::AwaitingConnection
    );

    let (mut first, _) = connect_async(socket_url(&obs_token)).await?;
    assert_eq!(
        runtime.browser_source_status(),
        BrowserSourceStatus::AwaitingConnection
    );
    first.send(hello.clone()).await?;
    assert!(
        timeout(Duration::from_secs(3), first.next())
            .await?
            .ok_or("missing OBS state")??
            .is_text()
    );
    wait_for_browser_source(&runtime, BrowserSourceStatus::Connected).await?;
    let (mut second, _) = connect_async(socket_url(&obs_token)).await?;
    // The second hello is handled in the live loop after the connection is counted.
    for message in [hello.clone(), hello] {
        second.send(message).await?;
        assert!(
            timeout(Duration::from_secs(3), second.next())
                .await?
                .ok_or("missing OBS state")??
                .is_text()
        );
    }
    first.close(None).await?;
    use tokio_tungstenite::tungstenite::{Error, error::ProtocolError};
    assert!(matches!(
        timeout(Duration::from_secs(3), first.next()).await?,
        None | Some(Ok(Message::Close(_)))
            | Some(Err(Error::Protocol(
                ProtocolError::ResetWithoutClosingHandshake
            )))
    ));
    assert_eq!(
        runtime.browser_source_status(),
        BrowserSourceStatus::Connected
    );
    second.close(None).await?;
    wait_for_browser_source(&runtime, BrowserSourceStatus::AwaitingConnection).await?;
    assert_eq!(runtime.preflight().obs_playback, CheckStatus::Warning);
    other.close(None).await?;
    runtime.shutdown().await?;
    Ok(())
}

async fn wait_for_browser_source(
    runtime: &StudioRuntime,
    status: BrowserSourceStatus,
) -> support::TestResult {
    timeout(Duration::from_secs(3), async {
        while runtime.browser_source_status() != status {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await?;
    Ok(())
}

#[tokio::test]
async fn picker_persists_selection_and_revocation_clears_preflight() -> support::TestResult {
    use live_quiz_persistence_sqlite::{
        LocalDatabase, PersistenceError,
        catalog::{CatalogAction, CatalogChange, CatalogCommit, CatalogSource},
    };
    let directory = tempfile::tempdir()?;
    let root = directory.path();
    support::overlay_assets(root)?;
    drop(support::seeded_database(root)?);
    let mut runtime = StudioRuntime::start(config(root)).await?;
    let page = runtime.pack_picker_page(None)?;
    assert_eq!(page.packs.len(), 1);
    assert!(page.selected.is_none());
    let selected = runtime.select_pack("package-1")?;
    assert_eq!(selected.version, "1.0.0");
    assert_eq!(runtime.select_pack("package-1")?, selected);
    assert!(matches!(
        runtime.select_pack("unknown"),
        Err(PersistenceError::GamePackUnavailable)
    ));
    assert_eq!(runtime.preflight().game_pack, CheckStatus::Passed);
    assert!(!runtime.preflight().can_start());
    runtime.shutdown().await?;

    let mut runtime = StudioRuntime::start(config(root)).await?;
    assert_eq!(runtime.preflight().game_pack, CheckStatus::Passed);
    assert_eq!(runtime.pack_picker_page(None)?.selected, Some(selected));
    let mut database = LocalDatabase::open(root.join("local.sqlite"))?;
    let source = CatalogSource {
        origin: "https://catalog.test",
        device_id: "demo-device",
    };
    let change = |action| CatalogChange {
        package_id: "package-1",
        game_pack_id: "pack-1",
        game_pack_version: "1.0.0",
        action,
    };
    database.commit_catalog_page(CatalogCommit {
        source,
        expected_cursor: None,
        next_cursor: "deprecated",
        changes: &[change(CatalogAction::Deprecated)],
    })?;
    assert!(
        runtime
            .pack_picker_page(None)?
            .selected
            .ok_or("selection missing")?
            .is_deprecated
    );
    database.commit_catalog_page(CatalogCommit {
        source,
        expected_cursor: Some("deprecated"),
        next_cursor: "revoked",
        changes: &[change(CatalogAction::Revoked)],
    })?;
    assert!(matches!(
        runtime.select_pack("package-1"),
        Err(PersistenceError::GamePackUnavailable)
    ));
    assert_eq!(runtime.preflight().game_pack, CheckStatus::Blocker);
    let page = runtime.pack_picker_page(None)?;
    assert!(page.packs.is_empty());
    assert!(page.selected.is_none());
    let sql = rusqlite::Connection::open(root.join("local.sqlite"))?;
    let selected: Option<String> =
        sql.query_row("SELECT selected_package_id FROM app_settings", [], |row| {
            row.get(0)
        })?;
    assert!(selected.is_none());
    runtime.shutdown().await?;
    Ok(())
}

#[test]
fn installed_pack_pages_have_no_gaps_and_omit_packs_without_enabled_questions()
-> support::TestResult {
    let directory = tempfile::tempdir()?;
    let root = directory.path();
    let mut database = support::seeded_database(root)?;
    let sql = rusqlite::Connection::open(root.join("local.sqlite"))?;
    for number in 2..=29 {
        let id = format!("package-{number:02}");
        sql.execute("INSERT INTO content_packages SELECT ?1, ?1, game_pack_version, manifest_json, manifest_sha256, status
            FROM content_packages WHERE package_id='package-1'", [&id])?;
        sql.execute("INSERT INTO game_packs SELECT ?1,title,category_id FROM game_packs WHERE package_id='package-1'", [&id])?;
        if number != 29 {
            sql.execute("INSERT INTO questions SELECT ?1,question_id,position,question_json FROM questions WHERE package_id='package-1'", [&id])?;
        }
    }
    let first = database.installed_pack_page(None)?;
    let second = database.installed_pack_page(first.next_after.as_deref())?;
    assert_eq!(first.packs.len(), 25);
    assert_eq!(second.packs.len(), 3);
    assert!(second.next_after.is_none());
    assert!(first.packs.last().ok_or("last package")?.package_id < second.packs[0].package_id);
    Ok(())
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
