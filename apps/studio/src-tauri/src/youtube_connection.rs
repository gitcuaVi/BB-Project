//! Commands that connect and disconnect a YouTube channel (09.01b, ADR 0054).
//!
//! The flow itself lives in the runtime crate. This module supplies the Windows pieces: the
//! default browser, the Credential Manager and the OAuth client ID built into this Studio.

use crate::secret_vault::CredentialManagerSecrets;
use live_quiz_studio_runtime::{
    StudioMode,
    youtube_connection::{
        BroadcastChoice, BrowserLauncher, ConnectionGate, DisconnectReport, LiveDiscoveryClient,
        OAuthClient, YoutubeConnection, YoutubeError, YoutubeStatus, google_oauth,
    },
    youtube_live::YoutubeLive,
};
use std::{path::Path, process::Command, sync::Arc, time::Duration};
use tauri::{AppHandle, Manager, State};

/// How long Disconnect waits for the chat reader to stop before it removes the credentials.
const READER_STOP_LIMIT: Duration = Duration::from_secs(5);

/// Desktop OAuth client of this build. Only a debug build lets the environment override it, so
/// a release Studio cannot be pointed at someone else's OAuth client.
const CLIENT_ID_VARIABLE: &str = "LQS_YOUTUBE_CLIENT_ID";
const CLIENT_SECRET_VARIABLE: &str = "LQS_YOUTUBE_CLIENT_SECRET";
const BUILT_IN_CLIENT_ID: Option<&str> = option_env!("LQS_YOUTUBE_CLIENT_ID");
const BUILT_IN_CLIENT_SECRET: Option<&str> = option_env!("LQS_YOUTUBE_CLIENT_SECRET");

/// Opens URLs through the Windows URL handler without going through a shell, so characters such
/// as `&` in the consent URL are never interpreted.
pub(crate) struct DefaultBrowser;

impl BrowserLauncher for DefaultBrowser {
    fn open(&self, url: &str) -> Result<(), YoutubeError> {
        // Absolute path, so a `rundll32.exe` planted in the working directory is never run.
        let system_root = std::env::var_os("SystemRoot").ok_or(YoutubeError::Browser)?;
        let launcher = Path::new(&system_root)
            .join("System32")
            .join("rundll32.exe");
        let status = Command::new(launcher)
            .args(["url.dll,FileProtocolHandler", url])
            .status()
            .map_err(|_| YoutubeError::Browser)?;
        status.success().then_some(()).ok_or(YoutubeError::Browser)
    }
}

type SystemConnection =
    YoutubeConnection<CredentialManagerSecrets, DefaultBrowser, OAuthClient, LiveDiscoveryClient>;

fn client_setting(variable: &str, built_in: Option<&str>) -> Option<String> {
    let from_environment = if cfg!(debug_assertions) {
        std::env::var(variable).ok()
    } else {
        None
    };
    from_environment.or_else(|| built_in.map(str::to_owned))
}

/// The OAuth client of this Studio, or `None` when no client ID is configured.
pub(crate) fn configured_oauth() -> Result<Option<OAuthClient>, YoutubeError> {
    google_oauth(
        client_setting(CLIENT_ID_VARIABLE, BUILT_IN_CLIENT_ID).as_deref(),
        client_setting(CLIENT_SECRET_VARIABLE, BUILT_IN_CLIENT_SECRET).as_deref(),
    )
}

pub(crate) fn connection(
    app: &AppHandle,
    gate: &Arc<ConnectionGate>,
) -> Result<SystemConnection, YoutubeError> {
    let mode = *app.state::<StudioMode>();
    let secrets = CredentialManagerSecrets::new(mode).map_err(YoutubeError::Secret)?;
    let oauth = configured_oauth()?;
    Ok(YoutubeConnection::new(
        Arc::new(secrets),
        DefaultBrowser,
        oauth,
        LiveDiscoveryClient::google().map_err(YoutubeError::Discovery)?,
        Arc::clone(gate),
        mode,
    ))
}

/// Logs only the stable error code, then hands the same code to the window.
pub(crate) fn report(app: &AppHandle, action: &str, error: YoutubeError) -> &'static str {
    crate::log(app, &format!("YouTube {action} failed: {}", error.code()));
    error.code()
}

#[tauri::command]
pub(crate) async fn youtube_status(
    app: AppHandle,
    gate: State<'_, Arc<ConnectionGate>>,
) -> Result<YoutubeStatus, &'static str> {
    let connection = connection(&app, &gate).map_err(|error| report(&app, "status", error))?;
    connection
        .status()
        .await
        .map_err(|error| report(&app, "status", error))
}

#[tauri::command]
pub(crate) async fn connect_youtube(
    app: AppHandle,
    gate: State<'_, Arc<ConnectionGate>>,
) -> Result<YoutubeStatus, &'static str> {
    let connection = connection(&app, &gate).map_err(|error| report(&app, "connect", error))?;
    let status = connection
        .connect()
        .await
        .map_err(|error| report(&app, "connect", error))?;
    crate::log(&app, "YouTube channel connected");
    // The browser window covered Studio during sign-in; bring it back.
    crate::reveal(&app);
    Ok(status)
}

#[tauri::command]
pub(crate) async fn list_youtube_broadcasts(
    app: AppHandle,
    gate: State<'_, Arc<ConnectionGate>>,
) -> Result<Vec<BroadcastChoice>, &'static str> {
    let connection = connection(&app, &gate).map_err(|error| report(&app, "list", error))?;
    connection
        .list_broadcasts()
        .await
        .map_err(|error| report(&app, "list", error))
}

#[tauri::command]
pub(crate) async fn select_youtube_broadcast(
    app: AppHandle,
    gate: State<'_, Arc<ConnectionGate>>,
    broadcast_id: String,
) -> Result<YoutubeStatus, &'static str> {
    let connection = connection(&app, &gate).map_err(|error| report(&app, "select", error))?;
    connection
        .select_broadcast(&broadcast_id)
        .await
        .map_err(|error| report(&app, "select", error))
}

#[tauri::command]
pub(crate) fn cancel_youtube_connect(gate: State<'_, Arc<ConnectionGate>>) {
    gate.cancel();
}

#[tauri::command]
pub(crate) async fn disconnect_youtube(
    app: AppHandle,
    gate: State<'_, Arc<ConnectionGate>>,
    live: State<'_, YoutubeLive>,
) -> Result<DisconnectReport, &'static str> {
    // The reader holds an access token that stays valid for up to an hour. Stop it first so no
    // chat is read after the person disconnected.
    live.stop_and_wait(READER_STOP_LIMIT).await;
    let connection = connection(&app, &gate).map_err(|error| report(&app, "disconnect", error))?;
    let outcome = connection
        .disconnect()
        .await
        .map_err(|error| report(&app, "disconnect", error))?;
    crate::log(&app, "YouTube channel disconnected");
    Ok(outcome)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn falls_back_to_the_value_built_into_this_studio() {
        let variable = "LQS_TEST_ONLY_YOUTUBE_SETTING";
        assert_eq!(
            client_setting(variable, Some("built-in")).as_deref(),
            Some("built-in")
        );
        assert_eq!(client_setting(variable, None), None);
    }
}
