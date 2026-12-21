//! Commands that connect Studio to OBS and keep the music bed ducked during announcements (11.05).
//!
//! The password is read from the Windows credential vault here and never reaches the window.
//! No command starts or stops a stream.

use crate::{StudioLifetime, secret_vault::CredentialManagerSecrets};
use live_quiz_studio_runtime::{
    StudioMode,
    obs_link::{
        ObsLink, ObsLinkError, ObsSettings, ObsSettingsStore, ObsStatus, ObsWebSocketPassword,
        journal_path, password_from, recover_pending_duck,
    },
    secret::{SecretError, SecretKind, SecretStore},
};
use std::path::PathBuf;
use std::sync::{Arc, PoisonError};
use std::time::Duration;
use tauri::{AppHandle, Manager, State};

/// Longest wait for OBS to take the music back to its level when Studio exits.
const EXIT_RESTORE_LIMIT: Duration = Duration::from_secs(10);

pub(crate) type SharedObsLink = Arc<ObsLink>;

fn data_dir(app: &AppHandle) -> Result<PathBuf, &'static str> {
    let lifetime = app
        .try_state::<StudioLifetime>()
        .ok_or("runtime_unavailable")?;
    let runtime = lifetime
        .runtime
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    runtime
        .as_ref()
        .and_then(|runtime| runtime.data_dir())
        .map(std::path::Path::to_path_buf)
        .ok_or("runtime_unavailable")
}

/// Builds the link and repairs a level that a crashed run left lowered. Called once at startup.
pub(crate) fn install(app: &AppHandle) -> Result<(), &'static str> {
    let (directory, announcing) = {
        let lifetime = app
            .try_state::<StudioLifetime>()
            .ok_or("runtime_unavailable")?;
        let runtime = lifetime
            .runtime
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let runtime = runtime.as_ref().ok_or("runtime_unavailable")?;
        let directory = runtime
            .data_dir()
            .map(std::path::Path::to_path_buf)
            .ok_or("runtime_unavailable")?;
        (directory, runtime.voice_announcing())
    };
    app.manage::<SharedObsLink>(Arc::new(ObsLink::new(journal_path(&directory), announcing)));

    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let Ok(Some(settings)) = ObsSettingsStore::in_directory(&directory).load() else {
            return;
        };
        let password = read_password(app.clone()).await.ok().flatten();
        match recover_pending_duck(journal_path(&directory), &settings, password.as_ref()).await {
            Ok(true) => crate::log(&app, "OBS music level restored after an unfinished duck"),
            Ok(false) => {}
            Err(error) => crate::log(
                &app,
                &format!("OBS music restore is pending: {}", error.code()),
            ),
        }
    });
    Ok(())
}

/// Hands the music back before the runtime stops. Never blocks exit for longer than the limit.
pub(crate) async fn restore_on_exit(app: &AppHandle) {
    let Some(link) = app.try_state::<SharedObsLink>() else {
        return;
    };
    let link = link.inner().clone();
    if !link.disconnect_within(EXIT_RESTORE_LIMIT).await {
        crate::log(app, "OBS music restore timed out while exiting");
    }
}

async fn read_password(app: AppHandle) -> Result<Option<ObsWebSocketPassword>, SecretError> {
    tauri::async_runtime::spawn_blocking(move || {
        let mode = *app.state::<StudioMode>();
        let secrets = CredentialManagerSecrets::new(mode)?;
        Ok(secrets
            .read(SecretKind::ObsWebSocketPassword)?
            .and_then(|value| password_from(&value)))
    })
    .await
    .map_err(|_| SecretError::Unavailable)?
}

fn report(app: &AppHandle, action: &str, error: &ObsLinkError) -> &'static str {
    crate::log(app, &format!("OBS {action} failed: {}", error.code()));
    error.code()
}

#[tauri::command]
pub(crate) fn obs_status(link: State<'_, SharedObsLink>) -> ObsStatus {
    link.status()
}

#[tauri::command]
pub(crate) fn obs_settings(app: AppHandle) -> Result<Option<ObsSettings>, &'static str> {
    ObsSettingsStore::in_directory(&data_dir(&app)?)
        .load()
        .map_err(|error| error.code())
}

#[tauri::command]
pub(crate) async fn connect_obs(
    app: AppHandle,
    link: State<'_, SharedObsLink>,
    port: u16,
    music_input: String,
    duck_db: f64,
) -> Result<ObsStatus, &'static str> {
    let settings = ObsSettings::new(port, &music_input, duck_db).map_err(|error| error.code())?;
    let password = read_password(app.clone())
        .await
        .map_err(|error| error.code())?;
    let status = link
        .connect(&settings, password.as_ref())
        .await
        .map_err(|error| report(&app, "connect", &error))?;
    // Remember the working setup so the next start can repair a lowered level on its own.
    if let Err(error) = ObsSettingsStore::in_directory(&data_dir(&app)?).save(&settings) {
        crate::log(
            &app,
            &format!("OBS settings were not saved: {}", error.code()),
        );
    }
    crate::log(&app, "OBS connected");
    Ok(status)
}

#[tauri::command]
pub(crate) async fn disconnect_obs(
    app: AppHandle,
    link: State<'_, SharedObsLink>,
) -> Result<ObsStatus, &'static str> {
    let status = link.disconnect().await;
    crate::log(&app, "OBS disconnected");
    Ok(status)
}
