//! Helper chung cho JSON boundary.
use serde::{Deserialize, Deserializer};

/// Field optional nhưng nếu có mặt thì phải có giá trị: `null` bị từ chối như schema yêu cầu.
/// Dùng với `#[serde(default, deserialize_with = "crate::json::present")]`.
pub(crate) fn present<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    deserializer: D,
) -> Result<Option<T>, D::Error> {
    T::deserialize(deserializer).map(Some)
}

/// Đọc body JSON bị giới hạn: MIME khác `application/json` → 415, vượt `limit` → 413
/// (kể cả chunked, dừng đọc tại giới hạn).
pub(crate) async fn read_json_body(
    request: axum::extract::Request,
    limit: usize,
) -> Result<axum::body::Bytes, axum::http::StatusCode> {
    use axum::http::StatusCode;
    if !is_json_content(request.headers()) {
        return Err(StatusCode::UNSUPPORTED_MEDIA_TYPE);
    }
    if declared_length(request.headers()).is_some_and(|length| length > limit) {
        return Err(StatusCode::PAYLOAD_TOO_LARGE);
    }
    axum::body::to_bytes(request.into_body(), limit)
        .await
        .map_err(|_| StatusCode::PAYLOAD_TOO_LARGE)
}

/// Content-Type essence là `application/json` (cho phép tham số như `charset`).
fn is_json_content(headers: &axum::http::HeaderMap) -> bool {
    headers
        .get(axum::http::header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split(';').next())
        .is_some_and(|essence| essence.trim().eq_ignore_ascii_case("application/json"))
}

fn declared_length(headers: &axum::http::HeaderMap) -> Option<usize> {
    headers
        .get(axum::http::header::CONTENT_LENGTH)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse().ok())
}
