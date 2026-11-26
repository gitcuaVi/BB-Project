//! 05.05 control-only mute endpoint; settings and game effects stay on the Engine worker.
use super::{CommandApi, mute::MuteCommand};
use axum::{
    Json, Router,
    extract::{Request, State},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
    routing::get,
};

pub(super) fn routes(api: Option<CommandApi>) -> Router {
    Router::new()
        .route("/control/voice-mute", get(state).post(set_muted))
        .with_state(api)
}
fn json_response(value: impl serde::Serialize) -> Response {
    ([(header::CACHE_CONTROL, "no-store")], Json(value)).into_response()
}
async fn state(State(api): State<Option<CommandApi>>, request: Request) -> Response {
    let Some(api) = api else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    if let Err(status) = super::http::require_control(&api.auth, &request) {
        return status.into_response();
    }
    match api.engine.mute_state().await {
        Ok(state) => json_response(state),
        Err(_) => StatusCode::SERVICE_UNAVAILABLE.into_response(),
    }
}
async fn set_muted(State(api): State<Option<CommandApi>>, request: Request) -> Response {
    let Some(api) = api else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    if let Err(status) = super::http::require_control(&api.auth, &request) {
        return status.into_response();
    }
    let body = match crate::json::read_json_body(request, 4096).await {
        Ok(body) => body,
        Err(status) => return status.into_response(),
    };
    let command = match MuteCommand::parse(&body) {
        Ok(command) => command,
        Err(_) => return StatusCode::BAD_REQUEST.into_response(),
    };
    match api.engine.set_voice_muted(command).await {
        Ok(result) => json_response(result),
        Err(_) => StatusCode::SERVICE_UNAVAILABLE.into_response(),
    }
}
