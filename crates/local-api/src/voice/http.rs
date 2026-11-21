//! HTTP adapter cho voice playback v1. Thứ tự kiểm: configured (503) → auth (401/403) →
//! job key (400) → owner/producer. Global middleware vẫn áp Host/Origin guard và no-store/nosniff.
use super::{
    ArtifactLookup, OverlayAuthRejection, OverlayClientId, ReadyVoiceArtifact, VoiceJobId,
    VoicePlayback,
    ack::{self, DedupVerdict, MAX_ACK_BYTES},
};
use axum::{
    Router,
    body::{Body, Bytes},
    extract::{Path, Request, State, rejection::PathRejection},
    http::{HeaderMap, HeaderValue, StatusCode, Uri, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use std::sync::{Arc, PoisonError};

type VoiceState = State<Option<VoicePlayback>>;

pub(crate) fn routes(voice: Option<VoicePlayback>) -> Router {
    Router::new()
        .route("/voice/{job_key}", get(audio))
        .route("/voice/{job_key}/manifest", get(manifest))
        .route("/voice/{job_key}/ack", post(acknowledge))
        .with_state(voice)
}

async fn audio(
    State(voice): VoiceState,
    uri: Uri,
    headers: HeaderMap,
    key: Result<Path<String>, PathRejection>,
) -> Response {
    // Range bị bỏ qua có chủ đích: v1 luôn trả 200 toàn bộ WAV.
    serve(voice, &uri, &headers, key, |artifact| {
        body_response(artifact.wav().clone(), "audio/wav")
    })
}

async fn manifest(
    State(voice): VoiceState,
    uri: Uri,
    headers: HeaderMap,
    key: Result<Path<String>, PathRejection>,
) -> Response {
    serve(voice, &uri, &headers, key, |artifact| {
        body_response(artifact.manifest_json().clone(), "application/json")
    })
}

fn serve(
    voice: Option<VoicePlayback>,
    uri: &Uri,
    headers: &HeaderMap,
    key: Result<Path<String>, PathRejection>,
    respond: impl FnOnce(&ReadyVoiceArtifact) -> Response,
) -> Response {
    let (voice, client, job) = match admit(voice, uri, headers, key) {
        Ok(admitted) => admitted,
        Err(status) => return status.into_response(),
    };
    match voice.artifacts.lookup(&job, &client) {
        ArtifactLookup::Ready(artifact) if artifact.voice_job_id() == &job => respond(&artifact),
        // Producer trả artifact của job khác là lỗi producer; không serve bytes sai.
        ArtifactLookup::Ready(_) | ArtifactLookup::Unavailable => {
            StatusCode::SERVICE_UNAVAILABLE.into_response()
        }
        ArtifactLookup::Unknown => StatusCode::NOT_FOUND.into_response(),
        ArtifactLookup::NotReady => StatusCode::CONFLICT.into_response(),
        ArtifactLookup::Gone => StatusCode::GONE.into_response(),
        ArtifactLookup::NotOwner => StatusCode::FORBIDDEN.into_response(),
    }
}

async fn acknowledge(
    State(voice): VoiceState,
    key: Result<Path<String>, PathRejection>,
    request: Request,
) -> StatusCode {
    let (voice, client, job) = match admit(voice, request.uri(), request.headers(), key) {
        Ok(admitted) => admitted,
        Err(status) => return status,
    };
    let body = match crate::json::read_json_body(request, MAX_ACK_BYTES).await {
        Ok(body) => body,
        Err(status) => return status,
    };
    let Ok(ack) = ack::parse_ack(&body) else {
        return StatusCode::BAD_REQUEST;
    };
    if ack.voice_job_id != job {
        return StatusCode::BAD_REQUEST;
    }
    if ack.client_id != client {
        return StatusCode::FORBIDDEN;
    }
    // Lock đồng bộ, không giữ qua `.await`; sink là non-blocking theo contract của port.
    let mut dedup = voice.dedup.lock().unwrap_or_else(PoisonError::into_inner);
    match dedup.check(&ack) {
        DedupVerdict::Conflict => StatusCode::CONFLICT,
        DedupVerdict::Duplicate => StatusCode::NO_CONTENT,
        DedupVerdict::New => match voice.acks.submit(ack.clone()) {
            Ok(()) => {
                dedup.record(ack);
                StatusCode::NO_CONTENT
            }
            Err(_) => StatusCode::SERVICE_UNAVAILABLE,
        },
    }
}

fn admit(
    voice: Option<VoicePlayback>,
    uri: &Uri,
    headers: &HeaderMap,
    key: Result<Path<String>, PathRejection>,
) -> Result<(VoicePlayback, OverlayClientId, VoiceJobId), StatusCode> {
    let voice = voice.ok_or(StatusCode::SERVICE_UNAVAILABLE)?;
    let client = authenticate(&voice, headers)?;
    // Key canonical không bao giờ chứa `%`; percent-encoded path là non-canonical.
    if uri.path().contains('%') {
        return Err(StatusCode::BAD_REQUEST);
    }
    let Ok(Path(key)) = key else {
        return Err(StatusCode::BAD_REQUEST);
    };
    let job = VoiceJobId::from_job_key(&key).ok_or(StatusCode::BAD_REQUEST)?;
    Ok((voice, client, job))
}

fn authenticate(voice: &VoicePlayback, headers: &HeaderMap) -> Result<OverlayClientId, StatusCode> {
    let bearer = crate::auth::bearer_from_headers(headers).ok_or(StatusCode::UNAUTHORIZED)?;
    voice
        .authenticator
        .authenticate_overlay(bearer)
        .map_err(|rejection| match rejection {
            OverlayAuthRejection::Unauthenticated => StatusCode::UNAUTHORIZED,
            OverlayAuthRejection::WrongRole => StatusCode::FORBIDDEN,
        })
}

fn body_response(bytes: Arc<[u8]>, content_type: &'static str) -> Response {
    let length = HeaderValue::from(bytes.len());
    let mut response = Body::from(Bytes::from_owner(bytes)).into_response();
    let headers = response.headers_mut();
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
    // HEAD dùng cùng handler; Content-Length tường minh để HEAD vẫn báo đúng kích thước.
    headers.insert(header::CONTENT_LENGTH, length);
    response
}
