//! Health of every platform source of the live session, for the Studio source panel (08.05).
//!
//! It is the same health the Overlay receives on the state stream, read from the runtime. The
//! command only reads: starting and stopping a source stays with that platform's own commands.

use crate::StudioLifetime;
use live_quiz_studio_runtime::sources::ConnectorStatus;
use std::sync::PoisonError;
use tauri::{AppHandle, Manager};

#[tauri::command]
pub(crate) fn live_sources(app: AppHandle) -> Vec<ConnectorStatus> {
    let Some(lifetime) = app.try_state::<StudioLifetime>() else {
        return Vec::new();
    };
    let runtime = lifetime
        .runtime
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    runtime
        .as_ref()
        .map(|runtime| runtime.sources())
        .unwrap_or_default()
}
