//! Commands that start and stop reading the picked YouTube live chat (09.05).
//!
//! The chat loop lives in the runtime crate. This module checks the channel is connected and a
//! broadcast is picked, tells the preflight that the connector is ready, and hands the loop the
//! Windows credential vault and the OAuth client of this Studio.

use crate::{
    StudioLifetime,
    secret_vault::CredentialManagerSecrets,
    youtube_connection::{configured_oauth, connection, report},
};
use live_quiz_studio_runtime::{
    StudioMode,
    platform_readiness::Platform,
    youtube_connection::{ConnectionGate, YoutubeError},
    youtube_live::{LiveError, LiveStatus, YoutubeLive, google_chat_transport},
};
use std::sync::{Arc, PoisonError};
use tauri::{AppHandle, Manager, State};

fn live_error(app: &AppHandle, action: &str, code: &'static str) -> &'static str {
    crate::log(app, &format!("YouTube live {action} failed: {code}"));
    code
}

fn set_youtube_ready(app: &AppHandle, is_ready: bool) {
    if let Some(lifetime) = app.try_state::<StudioLifetime>() {
        let mut runtime = lifetime
            .runtime
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some(runtime) = runtime.as_mut() {
            runtime.set_platform_ready(Platform::Youtube, is_ready);
        }
    }
}

#[tauri::command]
pub(crate) fn youtube_live_status(live: State<'_, YoutubeLive>) -> LiveStatus {
    live.status()
}

#[tauri::command]
pub(crate) async fn start_youtube_live(
    app: AppHandle,
    gate: State<'_, Arc<ConnectionGate>>,
    live: State<'_, YoutubeLive>,
) -> Result<LiveStatus, &'static str> {
    let fail = |action: &str, error: YoutubeError| report(&app, action, error);
    let connection = connection(&app, &gate).map_err(|error| fail("live start", error))?;
    let status = connection
        .status()
        .await
        .map_err(|error| fail("live start", error))?;
    if !status.is_connected {
        return Err(fail("live start", YoutubeError::NotConnected));
    }
    let chat = gate
        .selected_live_chat()
        .ok_or_else(|| fail("live start", YoutubeError::BroadcastUnavailable))?;
    let oauth = configured_oauth()
        .map_err(|error| fail("live start", error))?
        .ok_or_else(|| fail("live start", YoutubeError::NotConfigured))?;
    let mode = *app.state::<StudioMode>();
    let secrets = CredentialManagerSecrets::new(mode)
        .map_err(|error| fail("live start", YoutubeError::Secret(error)))?;
    let transport = google_chat_transport(Arc::new(secrets), Arc::new(oauth))
        .map_err(|error: LiveError| live_error(&app, "start", error.code()))?;

    let parts = {
        let lifetime = app
            .try_state::<StudioLifetime>()
            .ok_or("runtime_unavailable")?;
        let mut runtime = lifetime
            .runtime
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let runtime = runtime.as_mut().ok_or("runtime_unavailable")?;
        // The connector counts as ready once a channel is connected and a broadcast is picked.
        runtime.set_platform_ready(Platform::Youtube, true);
        runtime.youtube_live_parts()
    }
    .ok_or_else(|| fail("live start", YoutubeError::SimulatorProfile))?;

    // The connector is only ready while a chat is being read: every way the loop can end hands
    // the readiness back, so a finished or failed reader cannot start a new session.
    let finished = app.clone();
    let on_finish = move |status: &LiveStatus| {
        set_youtube_ready(&finished, false);
        crate::log(
            &finished,
            &format!(
                "YouTube chat reading ended: {:?} {}",
                status.phase,
                status.error_code.unwrap_or("no_error")
            ),
        );
    };
    match live.start(parts, chat, transport, on_finish).await {
        Ok(started) => {
            crate::log(&app, "YouTube chat reading started");
            Ok(started)
        }
        // A second click while a chat is being read must not take the readiness away from it.
        Err(LiveError::Busy) => Err(LiveError::Busy.code()),
        Err(error) => {
            set_youtube_ready(&app, false);
            Err(live_error(&app, "start", error.code()))
        }
    }
}

#[tauri::command]
pub(crate) fn stop_youtube_live(app: AppHandle, live: State<'_, YoutubeLive>) -> LiveStatus {
    live.stop();
    crate::log(&app, "YouTube chat reading stop requested");
    live.status()
}
