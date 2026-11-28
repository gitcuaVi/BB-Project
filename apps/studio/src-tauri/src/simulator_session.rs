use crate::StudioLifetime;
use live_quiz_studio_runtime::simulator_session::{
    SimulatorRoundResult, SimulatorSessionStatus, SimulatorSessions,
};
use std::sync::PoisonError;
use tauri::{AppHandle, Manager};

fn controls(app: &AppHandle) -> Result<Option<SimulatorSessions>, &'static str> {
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
        .simulator_sessions())
}

#[tauri::command]
pub(crate) async fn simulator_session_status(
    app: AppHandle,
) -> Result<Option<SimulatorSessionStatus>, &'static str> {
    match controls(&app)? {
        Some(sessions) => sessions
            .status()
            .await
            .map(Some)
            .map_err(|error| error.code()),
        None => Ok(None),
    }
}

#[tauri::command]
pub(crate) async fn start_simulator_session(
    app: AppHandle,
) -> Result<SimulatorSessionStatus, &'static str> {
    controls(&app)?
        .ok_or("simulator_disabled")?
        .start()
        .await
        .map_err(|error| error.code())
}

#[tauri::command]
pub(crate) async fn abort_simulator_session(
    app: AppHandle,
    session_id: String,
) -> Result<SimulatorSessionStatus, &'static str> {
    controls(&app)?
        .ok_or("simulator_disabled")?
        .abort(&session_id)
        .await
        .map_err(|error| error.code())
}

#[tauri::command]
pub(crate) async fn run_simulator_round(
    app: AppHandle,
    session_id: String,
    answer: String,
) -> Result<SimulatorRoundResult, &'static str> {
    controls(&app)?
        .ok_or("simulator_disabled")?
        .run_round(&session_id, answer)
        .await
        .map_err(|error| error.code())
}
