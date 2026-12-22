//! `GET /assets/{asset_id}`: ảnh câu hỏi của phiên đang chơi. Thẻ `<img>` không gửi được bearer, nên
//! route dựa vào Host/Origin/Sec-Fetch-Site guard chung như `/avatar`, và port chỉ trả ảnh của phiên
//! đang mở.
use axum::{
    Router,
    body::Bytes,
    extract::{Path, State, rejection::PathRejection},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
    routing::get,
};
use std::{error::Error, sync::Arc};
use tokio::task::spawn_blocking;

const MAX_ASSET_ID_CHARS: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuestionImageType {
    Png,
    Jpeg,
    Webp,
}
impl QuestionImageType {
    pub fn from_media_type(media_type: &str) -> Option<Self> {
        match media_type {
            "image/png" => Some(Self::Png),
            "image/jpeg" => Some(Self::Jpeg),
            "image/webp" => Some(Self::Webp),
            _ => None,
        }
    }
    fn as_media_type(self) -> &'static str {
        match self {
            Self::Png => "image/png",
            Self::Jpeg => "image/jpeg",
            Self::Webp => "image/webp",
        }
    }
}

pub struct QuestionImage {
    pub image_type: QuestionImageType,
    pub bytes: Vec<u8>,
}
impl std::fmt::Debug for QuestionImage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("QuestionImage")
            .field("image_type", &self.image_type)
            .field("size_bytes", &self.bytes.len())
            .finish()
    }
}

/// Nguồn ảnh do app cung cấp. Được gọi trên blocking thread, nên có thể đọc đĩa.
pub trait QuestionImageSource: std::fmt::Debug + Send + Sync {
    /// `None` khi phiên đang mở không có ảnh này.
    fn load(&self, asset_id: &str) -> Result<Option<QuestionImage>, Box<dyn Error + Send + Sync>>;
}

type ImagesState = State<Option<Arc<dyn QuestionImageSource>>>;

pub(crate) fn routes(images: Option<Arc<dyn QuestionImageSource>>) -> Router {
    Router::new()
        .route("/assets/{asset_id}", get(question_image))
        .with_state(images)
}

async fn question_image(
    State(images): ImagesState,
    asset_id: Result<Path<String>, PathRejection>,
) -> Response {
    let Some(images) = images else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    let Ok(Path(asset_id)) = asset_id else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    if asset_id.chars().count() > MAX_ASSET_ID_CHARS {
        return StatusCode::BAD_REQUEST.into_response();
    }
    match spawn_blocking(move || images.load(&asset_id)).await {
        Ok(Ok(Some(image))) => (
            [(header::CONTENT_TYPE, image.image_type.as_media_type())],
            Bytes::from(image.bytes),
        )
            .into_response(),
        Ok(Ok(None)) => StatusCode::NOT_FOUND.into_response(),
        // Nội dung lỗi có thể chứa đường dẫn local, nên client chỉ nhận status.
        Ok(Err(_)) | Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}
