use crate::{
    OVERLAY_CSP, OverlayAssets, Readiness,
    avatar::{AvatarError, AvatarProxy},
    commands::{self, CommandApi, EventIngressApi},
    question_images::{self, QuestionImageSource},
    sync::{self, StateSyncApi},
    voice::{self, VoicePlayback},
};
use axum::{
    Json, Router,
    extract::{Path, Query, Request, State},
    http::{HeaderValue, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Redirect, Response},
    routing::get,
};
use std::sync::Arc;
#[derive(Clone)]
struct AppState {
    assets: OverlayAssets,
    readiness: Readiness,
    avatars: AvatarProxy,
}
/// Service tùy chọn của Local API; thiếu service nào thì route tương ứng trả 503 (fail closed).
#[derive(Debug, Clone, Default)]
pub struct RuntimeServices {
    /// `/voice/*` (05.01c): cần auth overlay và voice producer.
    pub voice: Option<VoicePlayback>,
    /// `POST /control/commands` (05.03): cần auth và Engine worker.
    pub commands: Option<CommandApi>,
    /// `/ws/overlay`, `/ws/control` (05.04): cần auth và state stream của worker.
    pub state: Option<StateSyncApi>,
    /// `POST /control/events` (06): PlatformEvent giả cho simulator/dev; mặc định tắt.
    pub events: Option<EventIngressApi>,
    /// `GET /assets/{asset_id}` (05.01d): ảnh câu hỏi của phiên đang mở.
    pub question_images: Option<Arc<dyn QuestionImageSource>>,
}
pub(crate) fn router(
    assets: OverlayAssets,
    readiness: Readiness,
    port: u16,
    services: RuntimeServices,
) -> Router {
    router_with_avatar(assets, readiness, port, AvatarProxy::default(), services)
}
pub(crate) fn router_with_avatar(
    assets: OverlayAssets,
    readiness: Readiness,
    port: u16,
    avatars: AvatarProxy,
    services: RuntimeServices,
) -> Router {
    let state = AppState {
        assets,
        readiness,
        avatars,
    };
    Router::new()
        .route(
            "/health",
            get(|| async { Json(serde_json::json!({"status":"ok"})) }),
        )
        .route("/ready", get(ready))
        .route(
            "/overlay",
            get(|| async { Redirect::permanent("/overlay/") }),
        )
        .route("/overlay/", get(index))
        .route("/overlay/{*path}", get(asset))
        .route("/avatar", get(avatar))
        .with_state(state)
        .merge(voice::routes(services.voice))
        .merge(commands::routes(services.commands))
        .merge(sync::routes(services.state))
        .merge(commands::event_routes(services.events))
        .merge(question_images::routes(services.question_images))
        .layer(middleware::from_fn(
            move |request: Request, next: Next| async move {
                let local = format!("127.0.0.1:{port}");
                let localhost = format!("localhost:{port}");
                let host = request.headers().get("host").and_then(|v| v.to_str().ok());
                let allowed_host = host == Some(local.as_str()) || host == Some(localhost.as_str());
                let allowed_origin = request.headers().get("origin").is_none_or(|o| {
                    o.to_str().is_ok_and(|o| {
                        o == format!("http://{local}") || o == format!("http://{localhost}")
                    })
                });
                let allowed_site = request
                    .headers()
                    .get("sec-fetch-site")
                    .is_none_or(|site| site == "same-origin" || site == "none");
                let mut response = if !allowed_host || !allowed_origin || !allowed_site {
                    StatusCode::FORBIDDEN.into_response()
                } else {
                    next.run(request).await
                };
                for (name, value) in [
                    ("content-security-policy", OVERLAY_CSP),
                    ("x-content-type-options", "nosniff"),
                    ("cache-control", "no-store"),
                    ("referrer-policy", "no-referrer"),
                ] {
                    response
                        .headers_mut()
                        .insert(name, HeaderValue::from_static(value));
                }
                response
            },
        ))
}
async fn ready(State(state): State<AppState>) -> Response {
    let ready = state.readiness.is_ready();
    (
        if ready {
            StatusCode::OK
        } else {
            StatusCode::SERVICE_UNAVAILABLE
        },
        Json(serde_json::json!({"ready":ready})),
    )
        .into_response()
}
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct AvatarQuery {
    src: String,
}
async fn avatar(
    State(state): State<AppState>,
    query: Result<Query<AvatarQuery>, axum::extract::rejection::QueryRejection>,
) -> Response {
    let Ok(Query(query)) = query else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    match state.avatars.load(&query.src).await {
        Ok(bytes) => (
            [("content-type", "image/png")],
            axum::body::Bytes::from_owner(bytes),
        )
            .into_response(),
        Err(error) => match error {
            AvatarError::InvalidUrl => StatusCode::BAD_REQUEST,
            AvatarError::BlockedAddress => StatusCode::FORBIDDEN,
            AvatarError::Busy => StatusCode::TOO_MANY_REQUESTS,
            AvatarError::Timeout => StatusCode::GATEWAY_TIMEOUT,
            AvatarError::ContentType | AvatarError::Decode(_) => StatusCode::UNSUPPORTED_MEDIA_TYPE,
            AvatarError::TooLarge => StatusCode::PAYLOAD_TOO_LARGE,
            AvatarError::Worker(_) => StatusCode::INTERNAL_SERVER_ERROR,
            _ => StatusCode::BAD_GATEWAY,
        }
        .into_response(),
    }
}
async fn index(State(state): State<AppState>) -> Response {
    serve_asset(&state, "index.html")
}
async fn asset(State(state): State<AppState>, Path(path): Path<String>) -> Response {
    serve_asset(&state, &path)
}
fn serve_asset(state: &AppState, path: &str) -> Response {
    if path
        .split('/')
        .any(|p| p == ".." || p == "." || p.starts_with('.'))
        || path.contains('\\')
    {
        return StatusCode::NOT_FOUND.into_response();
    }
    let Some(asset) = state.assets.files.get(path) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    (
        [("content-type", asset.mime)],
        axum::body::Bytes::from_owner(asset.bytes.clone()),
    )
        .into_response()
}
