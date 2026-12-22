use super::*;
use live_quiz_studio_runtime::browser_source::{
    BrowserSourceLink, BrowserSourceStatus, ObsPlaybackCheckError,
};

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
async fn obs_playback_confirmation_tracks_ready_sockets_and_expires_on_disconnect()
-> support::TestResult {
    use live_quiz_local_api::voice::OverlayClientId;
    let folder = tempfile::tempdir()?;
    support::overlay_assets(folder.path())?;
    let mut runtime = StudioRuntime::start(config(folder.path())).await?;
    assert_eq!(
        runtime.browser_source_status(),
        BrowserSourceStatus::AwaitingUrl
    );
    assert_eq!(
        runtime.browser_source_health().link,
        BrowserSourceLink::AwaitingUrl
    );
    assert_eq!(
        runtime.set_obs_playback_confirmation(true),
        Err(ObsPlaybackCheckError::BrowserSourceNotConnected)
    );
    let url = reqwest::Url::parse(runtime.browser_source_url()?.expose())?;
    let obs_token = url
        .query_pairs()
        .find(|(name, _)| name == "token")
        .ok_or("overlay grant missing")?
        .1
        .into_owned();
    let other_token = runtime.issue_overlay(OverlayClientId::new("other-overlay")?)?;
    let address = runtime.address();
    let socket_url = |token: &str| format!("ws://{address}/ws/overlay?token={token}");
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
    assert_eq!(
        runtime.set_obs_playback_confirmation(true),
        Err(ObsPlaybackCheckError::BrowserSourceNotConnected)
    );
    // Another overlay being connected says nothing about OBS.
    assert_eq!(
        runtime.browser_source_health().link,
        BrowserSourceLink::NeverConnected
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
    for _ in 0..2 {
        runtime.set_obs_playback_confirmation(true)?;
        assert_eq!(runtime.preflight().obs_playback, CheckStatus::Passed);
    }
    runtime.pack_picker_page(None)?;
    let (mut second, _) = connect_async(socket_url(&obs_token)).await?;
    // The second hello is handled in the live loop after the connection is counted.
    for message in [hello.clone(), hello.clone()] {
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
        BrowserSourceStatus::PlaybackConfirmed
    );
    // Closing one of two sockets is not a drop.
    let health = runtime.browser_source_health();
    assert_eq!(health.link, BrowserSourceLink::Connected);
    assert_eq!(health.reconnects, 0);
    second.close(None).await?;
    wait_for_browser_source(&runtime, BrowserSourceStatus::AwaitingConnection).await?;
    assert_eq!(runtime.preflight().obs_playback, CheckStatus::Warning);
    let dropped = runtime.browser_source_health();
    assert_eq!(dropped.link, BrowserSourceLink::Offline);
    assert!(dropped.offline_for_ms.is_some());
    let (mut reconnected, _) = connect_async(socket_url(&obs_token)).await?;
    reconnected.send(hello).await?;
    wait_for_browser_source(&runtime, BrowserSourceStatus::Connected).await?;
    // Coming back after the drop counts as one reload and clears the offline time.
    let back = runtime.browser_source_health();
    assert_eq!(back.link, BrowserSourceLink::Connected);
    assert_eq!(back.reconnects, 1);
    assert_eq!(back.offline_for_ms, None);
    assert_eq!(runtime.preflight().obs_playback, CheckStatus::Warning);
    runtime.set_obs_playback_confirmation(true)?;
    for _ in 0..2 {
        runtime.set_obs_playback_confirmation(false)?;
        assert_eq!(
            runtime.browser_source_status(),
            BrowserSourceStatus::Connected
        );
        assert_eq!(runtime.preflight().obs_playback, CheckStatus::Warning);
    }
    runtime.set_obs_playback_confirmation(true)?;
    assert_eq!(runtime.preflight().obs_playback, CheckStatus::Passed);
    other.close(None).await?;
    runtime.shutdown().await?;
    let restarted = StudioRuntime::start(config(folder.path())).await?;
    assert_eq!(restarted.preflight().obs_playback, CheckStatus::Warning);
    restarted.shutdown().await?;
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
