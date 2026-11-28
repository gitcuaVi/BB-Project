//! HTTP adapter: auth (401/403) → MIME/size (415/413) → parse → worker. Business outcome nằm
//! trong body `GameCommandResult` với HTTP 200; HTTP status khác chỉ cho lỗi transport/auth.
use super::{
    CommandApi, EventIngressApi, Reply, SubmitError,
    wire::{CommandResult, ErrorCode, MAX_COMMAND_BYTES, ParseError, parse_command},
};
use crate::auth::{AuthRejection, LocalAuth, LocalRole, bearer_from_headers};
use axum::{
    Json, Router,
    extract::{Request, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::post,
};
use live_quiz_game_engine::ingestion::MAX_EVENT_BYTES;

pub(crate) fn routes(api: Option<CommandApi>) -> Router {
    Router::new()
        .route("/control/commands", post(submit))
        .with_state(api.clone())
        .merge(super::mute_http::routes(api))
}

pub(crate) fn event_routes(api: Option<EventIngressApi>) -> Router {
    Router::new()
        .route("/control/events", post(ingest))
        .with_state(api)
}

pub(super) fn require_control(auth: &LocalAuth, request: &Request) -> Result<(), StatusCode> {
    let bearer = bearer_from_headers(request.headers()).ok_or(StatusCode::UNAUTHORIZED)?;
    match auth.require(bearer, LocalRole::Control) {
        Ok(_) => Ok(()),
        Err(AuthRejection::Unauthenticated) => Err(StatusCode::UNAUTHORIZED),
        Err(AuthRejection::WrongRole) => Err(StatusCode::FORBIDDEN),
    }
}

/// Response dev-only (không phải contract): `{"status": ..., "code": ...}`. HTTP 200 cho mọi
/// kết quả Engine; 503 khi worker bận/dừng để simulator giảm tốc và gửi lại.
async fn ingest(State(api): State<Option<EventIngressApi>>, request: Request) -> Response {
    let Some(api) = api else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    if let Err(status) = require_control(&api.auth, &request) {
        return status.into_response();
    }
    let body = match crate::json::read_json_body(request, MAX_EVENT_BYTES).await {
        Ok(body) => body,
        Err(status) => return status.into_response(),
    };
    match api
        .engine
        .ingest(body.to_vec(), api.required_platform, None)
        .await
    {
        Ok(outcome) => {
            let mut response = serde_json::json!({"status": outcome.status()});
            if let Some(code) = outcome.code() {
                response["code"] = code.into();
            }
            Json(response).into_response()
        }
        Err(SubmitError::Busy | SubmitError::Stopped | SubmitError::Timeout) => {
            StatusCode::SERVICE_UNAVAILABLE.into_response()
        }
    }
}

async fn submit(State(api): State<Option<CommandApi>>, request: Request) -> Response {
    let Some(api) = api else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    if let Err(status) = require_control(&api.auth, &request) {
        return status.into_response();
    }
    let body = match crate::json::read_json_body(request, MAX_COMMAND_BYTES).await {
        Ok(body) => body,
        Err(status) => return status.into_response(),
    };
    let command = match parse_command(&body) {
        Ok(command) => command,
        Err(ParseError::Unidentifiable) => return StatusCode::BAD_REQUEST.into_response(),
        Err(ParseError::Rejected { command_id, code }) => {
            let result = CommandResult::rejected(command_id, api.engine.now_utc(), code);
            return Json(result.to_json(false)).into_response();
        }
    };
    let command_id = command.command_id.clone();
    match api.engine.submit(command, api.start_readiness()).await {
        Ok(Reply::Completed { result, duplicate }) => {
            Json(result.to_json(duplicate)).into_response()
        }
        Ok(Reply::PreflightBlocked) | Err(SubmitError::Busy | SubmitError::Stopped) => {
            StatusCode::SERVICE_UNAVAILABLE.into_response()
        }
        Err(SubmitError::Timeout) => {
            let result = CommandResult::rejected(
                command_id,
                api.engine.now_utc(),
                ErrorCode::CommandTimeout,
            );
            Json(result.to_json(false)).into_response()
        }
    }
}
