use super::*;
use live_quiz_studio_runtime::{StudioMode, browser_source::BrowserSourceStatus};
use reqwest::{Client, Method, Url};
use serde_json::Value;

#[tokio::test]
async fn preview_reads_engine_state_without_control_voice_or_obs_presence() -> support::TestResult {
    let folder = tempfile::tempdir()?;
    let root = folder.path();
    support::overlay_assets(root)?;
    let profile = StudioMode::Simulator.data_dir(root);
    std::fs::create_dir(&profile)?;
    support::seeded_database(&profile)?.select_installed_pack("package-1")?;
    let mut runtime = StudioRuntime::start_in_mode(config(root), StudioMode::Simulator).await?;
    runtime.browser_source_url()?;
    let address = runtime.address();
    let issued = runtime.overlay_preview_url()?;
    let url = Url::parse(issued.expose())?;
    let token = url
        .fragment()
        .and_then(|part| part.strip_prefix("preview="))
        .ok_or("preview token missing")?;
    assert!(!format!("{issued:?}").contains(token));
    assert_eq!(url.host_str(), Some("127.0.0.1"));
    assert_eq!(url.port(), Some(address.port()));
    assert_eq!(url.path(), "/overlay/");
    assert!(url.query().is_none());
    assert!(runtime.overlay_preview_url()?.expose() == url.as_str());

    let overlay_socket = format!("ws://{address}/ws/overlay?token={token}");
    let (mut socket, _) = connect_async(&overlay_socket).await?;
    socket
        .send(Message::text(
            r#"{"schema_version":1,"message_type":"hello"}"#,
        ))
        .await?;
    let snapshot = timeout(Duration::from_secs(3), socket.next())
        .await?
        .ok_or("no snapshot")??;
    let snapshot: Value = serde_json::from_str(snapshot.to_text()?)?;
    assert_eq!(snapshot["message_type"], "snapshot");
    assert_eq!(snapshot["session"], Value::Null);
    assert_eq!(
        runtime.browser_source_status(),
        BrowserSourceStatus::AwaitingConnection
    );

    let session = runtime
        .simulator_sessions()
        .ok_or("missing Simulator controls")?
        .start()
        .await?
        .session_id
        .ok_or("Simulator session missing")?;
    let update = timeout(Duration::from_secs(3), socket.next())
        .await?
        .ok_or("no state update")??;
    let update: Value = serde_json::from_str(update.to_text()?)?;
    assert_eq!(update["payload"]["session"]["session_id"], session);
    assert!(matches!(
        connect_async(format!("ws://{address}/ws/control?token={token}")).await,
        Err(tokio_tungstenite::tungstenite::Error::Http(response)) if response.status() == 403
    ));
    let web = Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(3))
        .build()?;
    for (method, path) in [
        (Method::POST, "control/commands"),
        (Method::GET, "voice/am9i"),
        (Method::GET, "voice/am9i/manifest"),
        (Method::POST, "voice/am9i/ack"),
    ] {
        let response = web
            .request(method, format!("http://{address}/{path}"))
            .bearer_auth(token)
            .send()
            .await?;
        assert_eq!(response.status(), 403, "{path}");
    }
    socket.close(None).await?;
    let (mut reopened, _) = connect_async(&overlay_socket).await?;
    reopened.close(None).await?;
    runtime.shutdown().await?;

    let mut restarted = StudioRuntime::start_in_mode(config(root), StudioMode::Simulator).await?;
    assert!(!restarted.overlay_preview_url()?.expose().contains(token));
    assert!(matches!(
        connect_async(format!("ws://{}/ws/overlay?token={token}", restarted.address())).await,
        Err(tokio_tungstenite::tungstenite::Error::Http(response)) if response.status() == 401
    ));
    restarted.shutdown().await?;
    Ok(())
}
