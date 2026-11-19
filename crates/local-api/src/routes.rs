use crate::{OVERLAY_CSP, OverlayAssets, Readiness};
use axum::{
    Json, Router,
    extract::{Path, Request, State},
    http::{HeaderValue, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Redirect, Response},
    routing::get,
};
#[derive(Clone)]
struct AppState {
    assets: OverlayAssets,
    readiness: Readiness,
}
pub(crate) fn router(assets: OverlayAssets, readiness: Readiness, port: u16) -> Router {
    let state = AppState { assets, readiness };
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
        .route("/avatar", get(unavailable))
        .route("/voice/{job}", get(unavailable))
        .with_state(state)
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
                let mut response = if !allowed_host || !allowed_origin {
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
async fn unavailable() -> StatusCode {
    StatusCode::SERVICE_UNAVAILABLE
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
