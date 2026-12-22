use crate::StudioLifetime;
use clipboard_win::{Clipboard, empty, options::NoClear, raw, register_format};
use live_quiz_studio_runtime::{
    StudioRuntime,
    browser_source::{BrowserSourceHealth, BrowserSourceStatus},
};
use std::sync::PoisonError;
use tauri::{AppHandle, Manager, WebviewWindow};

const PRIVATE_CLIPBOARD_FORMAT: &str = "ExcludeClipboardContentFromMonitorProcessing";

#[tauri::command]
pub(crate) async fn copy_obs_browser_source(window: WebviewWindow) -> Result<(), &'static str> {
    copy_obs_url(window, |runtime| {
        runtime
            .browser_source_url()
            .map(|url| url.expose().to_owned())
            .map_err(|_| "obs_source_unavailable")
    })
    .await
}

#[tauri::command]
pub(crate) async fn copy_obs_diagnostics_url(window: WebviewWindow) -> Result<(), &'static str> {
    copy_obs_url(window, |runtime| Ok(runtime.obs_diagnostics_url())).await
}

async fn copy_obs_url(
    window: WebviewWindow,
    url: impl FnOnce(&mut StudioRuntime) -> Result<String, &'static str> + Send + 'static,
) -> Result<(), &'static str> {
    tauri::async_runtime::spawn_blocking(move || {
        let url = with_runtime(window.app_handle(), url)?;
        let owner = window.hwnd().map_err(|_| "obs_clipboard_unavailable")?;
        let marker =
            register_format(PRIVATE_CLIPBOARD_FORMAT).ok_or("obs_clipboard_unavailable")?;
        let _clipboard = Clipboard::new_attempts_for(owner.0.cast(), 10)
            .map_err(|_| "obs_clipboard_unavailable")?;
        empty().map_err(|_| "obs_clipboard_unavailable")?;
        raw::set_without_clear(marker.get(), &[0]).map_err(|_| "obs_clipboard_unavailable")?;
        raw::set_string_with(&url, NoClear).map_err(|_| "obs_clipboard_unavailable")
    })
    .await
    .map_err(|_| "obs_clipboard_unavailable")?
}

#[tauri::command]
pub(crate) async fn obs_browser_source_status(
    app: AppHandle,
) -> Result<BrowserSourceStatus, &'static str> {
    tauri::async_runtime::spawn_blocking(move || {
        with_runtime(&app, |runtime| Ok(runtime.browser_source_status()))
    })
    .await
    .map_err(|_| "runtime_unavailable")?
}

/// Read-only, polled by the window to notice a Browser Source that drops or reloads mid-live.
#[tauri::command]
pub(crate) async fn obs_browser_source_health(
    app: AppHandle,
) -> Result<BrowserSourceHealth, &'static str> {
    tauri::async_runtime::spawn_blocking(move || {
        with_runtime(&app, |runtime| Ok(runtime.browser_source_health()))
    })
    .await
    .map_err(|_| "runtime_unavailable")?
}

#[tauri::command]
pub(crate) async fn set_obs_playback_confirmation(
    app: AppHandle,
    confirmed: bool,
) -> Result<BrowserSourceStatus, &'static str> {
    tauri::async_runtime::spawn_blocking(move || {
        with_runtime(&app, |runtime| {
            runtime
                .set_obs_playback_confirmation(confirmed)
                .map_err(|_| "obs_browser_source_disconnected")?;
            Ok(runtime.browser_source_status())
        })
    })
    .await
    .map_err(|_| "runtime_unavailable")?
}

fn with_runtime<T>(
    app: &AppHandle,
    action: impl FnOnce(&mut StudioRuntime) -> Result<T, &'static str>,
) -> Result<T, &'static str> {
    let state = app
        .try_state::<StudioLifetime>()
        .ok_or("runtime_unavailable")?;
    let mut runtime = state.runtime.lock().unwrap_or_else(PoisonError::into_inner);
    action(runtime.as_mut().ok_or("runtime_unavailable")?)
}
