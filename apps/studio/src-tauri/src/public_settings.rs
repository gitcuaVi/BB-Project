use crate::{StudioLifetime, log};
use live_quiz_studio_runtime::{
    StudioRuntime,
    public_settings::{PersistenceError, PublicSettings},
};
use serde::Serialize;
use std::sync::PoisonError;
use tauri::{AppHandle, Manager};

#[derive(Serialize)]
pub(crate) struct SettingsView {
    audio_volume_percent: u8,
    raw_comment_retention_hours: u32,
    completed_session_retention_hours: u32,
}

impl From<PublicSettings> for SettingsView {
    fn from(settings: PublicSettings) -> Self {
        Self {
            audio_volume_percent: settings.audio_volume_percent(),
            raw_comment_retention_hours: settings.raw_comment_retention_hours(),
            completed_session_retention_hours: settings.completed_session_retention_hours(),
        }
    }
}

fn with_runtime<T>(
    app: &AppHandle,
    action: impl FnOnce(&StudioRuntime) -> Result<T, PersistenceError>,
) -> Result<T, &'static str> {
    let state = app
        .try_state::<StudioLifetime>()
        .ok_or("runtime_unavailable")?;
    let runtime = state.runtime.lock().unwrap_or_else(PoisonError::into_inner);
    let runtime = runtime.as_ref().ok_or("runtime_unavailable")?;
    action(runtime).map_err(|error| {
        log(app, &format!("Could not use public settings: {error}"));
        "settings_storage_error"
    })
}

#[tauri::command]
pub(crate) async fn public_settings(app: AppHandle) -> Result<SettingsView, &'static str> {
    tauri::async_runtime::spawn_blocking(move || {
        with_runtime(&app, |runtime| {
            runtime.public_settings().map(SettingsView::from)
        })
    })
    .await
    .map_err(|_| "settings_storage_error")?
}

#[tauri::command]
pub(crate) async fn save_public_settings(
    app: AppHandle,
    audio_volume_percent: u8,
    raw_comment_retention_hours: u32,
    completed_session_retention_hours: u32,
) -> Result<SettingsView, &'static str> {
    let settings = PublicSettings::new(
        audio_volume_percent,
        raw_comment_retention_hours,
        completed_session_retention_hours,
    )
    .map_err(|_| "settings_invalid")?;
    tauri::async_runtime::spawn_blocking(move || {
        with_runtime(&app, |runtime| {
            runtime
                .save_public_settings(settings)
                .map(SettingsView::from)
        })
    })
    .await
    .map_err(|_| "settings_storage_error")?
}
