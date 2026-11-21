//! HTTP adapter: auth (401/403) → MIME/size (415/413) → parse → worker. Business outcome nằm
//! trong body `GameCommandResult` với HTTP 200; HTTP status khác chỉ cho lỗi transport/auth.
use super::{
    CommandApi, SubmitError,
    wire::{CommandResult, ErrorCode, MAX_COMMAND_BYTES, ParseError, parse_command},
};
use crate::auth::{AuthRejection, LocalRole, bearer_from_headers};
use axum::{
    Json, Router,
    extract::{Request, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::post,
};

pub(crate) fn routes(api: Option<CommandApi>) -> Router {
    Router::new()
        .route("/control/commands", post(submit))
        .with_state(api)
}

async fn submit(State(api): State<Option<CommandApi>>, request: Request) -> Response {
    let Some(api) = api else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    let Some(bearer) = bearer_from_headers(request.headers()) else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    match api.auth.require(bearer, LocalRole::Control) {
        Ok(_) => {}
        Err(AuthRejection::Unauthenticated) => return StatusCode::UNAUTHORIZED.into_response(),
        Err(AuthRejection::WrongRole) => return StatusCode::FORBIDDEN.into_response(),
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
    match api.engine.submit(command).await {
        Ok(reply) => Json(reply.result.to_json(reply.duplicate)).into_response(),
        Err(SubmitError::Busy | SubmitError::Stopped) => {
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
