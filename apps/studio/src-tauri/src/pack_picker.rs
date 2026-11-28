use crate::{StudioLifetime, log};
use live_quiz_studio_runtime::{
    StudioRuntime,
    pack_selection::{PackSummary, PersistenceError},
};
use serde::Serialize;
use std::sync::PoisonError;
use tauri::{AppHandle, Manager};

#[derive(Serialize)]
pub(crate) struct PackOption {
    package_id: String,
    version: String,
    title: String,
    is_deprecated: bool,
}

impl From<PackSummary> for PackOption {
    fn from(pack: PackSummary) -> Self {
        Self {
            package_id: pack.package_id,
            version: pack.version,
            title: pack.title,
            is_deprecated: pack.is_deprecated,
        }
    }
}

#[derive(Serialize)]
pub(crate) struct PackPage {
    packs: Vec<PackOption>,
    selected: Option<PackOption>,
    next_after: Option<String>,
}

pub(crate) fn with_runtime<T>(
    app: &AppHandle,
    action: impl FnOnce(&mut StudioRuntime) -> Result<T, PersistenceError>,
) -> Result<T, &'static str> {
    let state = app
        .try_state::<StudioLifetime>()
        .ok_or("runtime_unavailable")?;
    let mut runtime = state.runtime.lock().unwrap_or_else(PoisonError::into_inner);
    let runtime = runtime.as_mut().ok_or("runtime_unavailable")?;
    action(runtime).map_err(|error| match error {
        PersistenceError::GamePackUnavailable => "pack_unavailable",
        other => {
            log(app, &format!("Could not use local pack picker: {other}"));
            "pack_storage_error"
        }
    })
}

#[tauri::command]
pub(crate) async fn pack_picker_page(
    app: AppHandle,
    after: Option<String>,
) -> Result<PackPage, &'static str> {
    tauri::async_runtime::spawn_blocking(move || {
        with_runtime(&app, |runtime| {
            let page = runtime.pack_picker_page(after.as_deref())?;
            Ok(PackPage {
                packs: page.packs.into_iter().map(PackOption::from).collect(),
                selected: page.selected.map(PackOption::from),
                next_after: page.next_after,
            })
        })
    })
    .await
    .map_err(|_| "pack_storage_error")?
}

#[tauri::command]
pub(crate) async fn select_local_pack(
    app: AppHandle,
    package_id: String,
) -> Result<PackOption, &'static str> {
    tauri::async_runtime::spawn_blocking(move || {
        with_runtime(&app, |runtime| {
            runtime.select_pack(&package_id).map(PackOption::from)
        })
    })
    .await
    .map_err(|_| "pack_storage_error")?
}
