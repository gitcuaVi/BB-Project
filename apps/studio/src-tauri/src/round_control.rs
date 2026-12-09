use crate::StudioLifetime;
use live_quiz_studio_runtime::round_control::{
    NativeRoundAction, NativeRoundCursor, NativeRoundStatus, StudioRoundControls,
};
use std::sync::PoisonError;
use tauri::{AppHandle, Manager};

fn controls(app: &AppHandle) -> Result<StudioRoundControls, &'static str> {
    let lifetime = app
        .try_state::<StudioLifetime>()
        .ok_or("runtime_unavailable")?;
    let runtime = lifetime
        .runtime
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    Ok(runtime
        .as_ref()
        .ok_or("runtime_unavailable")?
        .round_controls())
}

#[tauri::command]
pub(crate) async fn round_control_status(
    app: AppHandle,
) -> Result<Option<NativeRoundStatus>, &'static str> {
    controls(&app)?.status().await.map_err(|error| error.code())
}

#[tauri::command]
pub(crate) async fn set_voice_mute(
    app: AppHandle,
    expected_revision: u64,
    is_muted: bool,
) -> Result<Option<NativeRoundStatus>, &'static str> {
    let controls = controls(&app)?;
    controls
        .set_voice_muted(expected_revision, is_muted)
        .await
        .map_err(|error| error.code())?;
    controls.status().await.map_err(|error| error.code())
}

#[tauri::command]
pub(crate) async fn apply_round_control(
    app: AppHandle,
    cursor: NativeRoundCursor,
    action: NativeRoundAction,
) -> Result<Option<NativeRoundStatus>, &'static str> {
    let controls = controls(&app)?;
    controls
        .apply(cursor, action)
        .await
        .map_err(|error| error.code())?;
    controls.status().await.map_err(|error| error.code())
}
