//! Tìm buổi live đang phát và `liveChatId` của nó (09.02).
//!
//! Module chỉ gọi `liveBroadcasts.list` bằng access token do Studio cấp. Kết quả chưa được tin:
//! mỗi buổi phải qua `Broadcast::live_chat` mới thành mục tiêu của luồng chat (09.03). Lỗi chỉ
//! mang category cố định, không mang URL, body hay token.

#[cfg(test)]
mod tests;

use crate::oauth::AccessToken;
use reqwest::{Client, StatusCode, Url, header};
use serde::Deserialize;
use std::fmt;
use std::time::Duration;

const BROADCASTS_ENDPOINT: &str = "https://www.googleapis.com/youtube/v3/liveBroadcasts";
/// Tối đa của API; một kênh hiếm khi có nhiều buổi đang phát cùng lúc.
const PAGE_SIZE: &str = "50";
/// Chỉ lấy trường cần dùng để giảm dung lượng và quota băng thông.
const FIELDS: &str = "items(id,snippet(title,liveChatId),status(lifeCycleStatus))";
const MAX_RESPONSE_BYTES: usize = 256 * 1024;
const MAX_ID_CHARS: usize = 256;
const MAX_TITLE_CHARS: usize = 200;
const UNTITLED: &str = "Buổi live không có tiêu đề";
const LIVE_STATUS: &str = "live";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LifeCycle {
    /// Đang phát công khai: người xem bình luận được.
    Live,
    /// Đang thử (`testing`), sắp phát (`liveStarting`) hoặc trạng thái khác.
    NotLive,
}

/// Một buổi live đọc từ YouTube.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Broadcast {
    broadcast_id: String,
    title: String,
    live_chat_id: Option<String>,
    life_cycle: LifeCycle,
}

impl Broadcast {
    /// Dựng một buổi live đã đọc ở nơi khác (adapter khác, test). Không kiểm lại ID hay tiêu
    /// đề: dữ liệu từ YouTube đã qua `LiveDiscoveryClient::list_active`.
    pub fn new(
        broadcast_id: impl Into<String>,
        title: impl Into<String>,
        live_chat_id: Option<String>,
        life_cycle: LifeCycle,
    ) -> Self {
        Self {
            broadcast_id: broadcast_id.into(),
            title: title.into(),
            live_chat_id,
            life_cycle,
        }
    }

    pub fn broadcast_id(&self) -> &str {
        &self.broadcast_id
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub const fn life_cycle(&self) -> LifeCycle {
        self.life_cycle
    }

    /// Chỉ buổi đang phát và có live chat mới là mục tiêu hợp lệ cho luồng chat.
    pub fn live_chat(&self) -> Result<LiveChat, DiscoveryError> {
        if self.life_cycle != LifeCycle::Live {
            return Err(DiscoveryError::NotLive);
        }
        let live_chat_id = self
            .live_chat_id
            .clone()
            .ok_or(DiscoveryError::NoLiveChat)?;
        Ok(LiveChat {
            broadcast_id: self.broadcast_id.clone(),
            live_chat_id,
            title: self.title.clone(),
        })
    }
}

/// Live chat đã kiểm: buổi đang phát và có `liveChatId`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiveChat {
    broadcast_id: String,
    live_chat_id: String,
    title: String,
}

impl LiveChat {
    pub fn broadcast_id(&self) -> &str {
        &self.broadcast_id
    }

    /// Giá trị truyền cho `YouTubeConnector::connect` làm `LiveReference`.
    pub fn live_chat_id(&self) -> &str {
        &self.live_chat_id
    }

    pub fn title(&self) -> &str {
        &self.title
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiscoveryError {
    /// Access token bị từ chối: cần kết nối lại.
    Unauthorized,
    /// Tài khoản không đủ quyền với API này.
    Forbidden,
    /// Kênh chưa bật tính năng phát trực tiếp.
    LiveStreamingNotEnabled,
    QuotaExceeded,
    RateLimited,
    Unavailable,
    TimedOut,
    InvalidResponse,
    /// Buổi live chưa phát công khai.
    NotLive,
    /// Buổi live không có live chat.
    NoLiveChat,
}

impl DiscoveryError {
    pub const fn code(self) -> &'static str {
        match self {
            Self::Unauthorized => "youtube_discovery_unauthorized",
            Self::Forbidden => "youtube_discovery_forbidden",
            Self::LiveStreamingNotEnabled => "youtube_discovery_live_streaming_not_enabled",
            Self::QuotaExceeded => "youtube_discovery_quota_exceeded",
            Self::RateLimited => "youtube_discovery_rate_limited",
            Self::Unavailable => "youtube_discovery_unavailable",
            Self::TimedOut => "youtube_discovery_timed_out",
            Self::InvalidResponse => "youtube_discovery_invalid_response",
            Self::NotLive => "youtube_discovery_not_live",
            Self::NoLiveChat => "youtube_discovery_no_live_chat",
        }
    }

    /// Phải đăng nhập lại để có access token hợp lệ.
    pub const fn requires_reconnect(self) -> bool {
        matches!(self, Self::Unauthorized)
    }

    /// Thử lại sau một lúc có thể thành công mà không cần người dùng làm gì.
    pub const fn is_retryable(self) -> bool {
        matches!(self, Self::RateLimited | Self::Unavailable | Self::TimedOut)
    }
}

impl fmt::Display for DiscoveryError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.code())
    }
}

impl std::error::Error for DiscoveryError {}

#[derive(Deserialize)]
struct BroadcastList {
    #[serde(default)]
    items: Vec<RawBroadcast>,
}

#[derive(Deserialize)]
struct RawBroadcast {
    id: Option<String>,
    snippet: Option<RawSnippet>,
    status: Option<RawStatus>,
}

#[derive(Deserialize)]
struct RawSnippet {
    title: Option<String>,
    #[serde(rename = "liveChatId")]
    live_chat_id: Option<String>,
}

#[derive(Deserialize)]
struct RawStatus {
    #[serde(rename = "lifeCycleStatus")]
    life_cycle_status: Option<String>,
}

#[derive(Deserialize)]
struct ErrorEnvelope {
    error: ErrorBody,
}

#[derive(Deserialize)]
struct ErrorBody {
    #[serde(default)]
    errors: Vec<ErrorItem>,
}

#[derive(Deserialize)]
struct ErrorItem {
    reason: Option<String>,
}

#[derive(Clone)]
pub struct LiveDiscoveryClient {
    endpoint: Url,
    http: Client,
}

impl fmt::Debug for LiveDiscoveryClient {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("LiveDiscoveryClient")
            .finish_non_exhaustive()
    }
}

impl LiveDiscoveryClient {
    pub fn google() -> Result<Self, DiscoveryError> {
        let endpoint =
            Url::parse(BROADCASTS_ENDPOINT).map_err(|_| DiscoveryError::InvalidResponse)?;
        Self::build(endpoint, true)
    }

    /// `https_only = false` chỉ dùng cho server giả lập trên loopback trong test.
    pub(crate) fn build(endpoint: Url, https_only: bool) -> Result<Self, DiscoveryError> {
        let http = Client::builder()
            .https_only(https_only)
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .retry(reqwest::retry::never())
            .connect_timeout(Duration::from_secs(5))
            .timeout(Duration::from_secs(15))
            .build()
            .map_err(|_| DiscoveryError::Unavailable)?;
        Ok(Self { endpoint, http })
    }

    /// Các buổi live đang phát của kênh đã đăng nhập (`broadcastStatus=active`). Mục không đọc
    /// được (thiếu ID, ID lạ) bị bỏ qua thay vì làm hỏng cả danh sách.
    pub async fn list_active(&self, token: &AccessToken) -> Result<Vec<Broadcast>, DiscoveryError> {
        let mut url = self.endpoint.clone();
        url.query_pairs_mut()
            .append_pair("part", "id,snippet,status")
            .append_pair("broadcastStatus", "active")
            .append_pair("maxResults", PAGE_SIZE)
            .append_pair("fields", FIELDS);
        let response = self
            .http
            .get(url)
            .bearer_auth(token.expose())
            .header(header::ACCEPT, "application/json")
            .send()
            .await
            .map_err(transport_error)?;
        let status = response.status();
        let body = read_body(response).await?;
        if status == StatusCode::OK {
            return parse_list(&body);
        }
        Err(map_failure(status, &body))
    }
}

fn parse_list(body: &[u8]) -> Result<Vec<Broadcast>, DiscoveryError> {
    let list: BroadcastList =
        serde_json::from_slice(body).map_err(|_| DiscoveryError::InvalidResponse)?;
    Ok(list.items.into_iter().filter_map(read_broadcast).collect())
}

fn read_broadcast(raw: RawBroadcast) -> Option<Broadcast> {
    let broadcast_id = raw.id.filter(|id| valid_id(id))?;
    let snippet = raw.snippet?;
    let live_chat_id = snippet.live_chat_id.filter(|id| valid_id(id));
    let is_live = raw
        .status
        .and_then(|status| status.life_cycle_status)
        .is_some_and(|status| status == LIVE_STATUS);
    Some(Broadcast {
        broadcast_id,
        title: display_title(snippet.title.as_deref()),
        live_chat_id,
        life_cycle: if is_live {
            LifeCycle::Live
        } else {
            LifeCycle::NotLive
        },
    })
}

fn valid_id(id: &str) -> bool {
    (1..=MAX_ID_CHARS).contains(&id.len()) && id.bytes().all(|byte| byte.is_ascii_graphic())
}

/// Tiêu đề do người dùng đặt: bỏ ký tự điều khiển, cắt theo ký tự (không cắt giữa ký tự UTF-8).
fn display_title(title: Option<&str>) -> String {
    let cleaned: String = title
        .unwrap_or_default()
        .chars()
        .filter(|character| !character.is_control())
        .take(MAX_TITLE_CHARS)
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        UNTITLED.to_owned()
    } else {
        trimmed.to_owned()
    }
}

fn map_failure(status: StatusCode, body: &[u8]) -> DiscoveryError {
    let reason = serde_json::from_slice::<ErrorEnvelope>(body)
        .ok()
        .and_then(|envelope| envelope.error.errors.into_iter().next())
        .and_then(|item| item.reason)
        .unwrap_or_default();
    match (status.as_u16(), reason.as_str()) {
        (401, _) => DiscoveryError::Unauthorized,
        (_, "quotaExceeded" | "dailyLimitExceeded") => DiscoveryError::QuotaExceeded,
        (429, _) | (_, "rateLimitExceeded" | "userRateLimitExceeded") => {
            DiscoveryError::RateLimited
        }
        (_, "liveStreamingNotEnabled") => DiscoveryError::LiveStreamingNotEnabled,
        (403, _) => DiscoveryError::Forbidden,
        (code, _) if code >= 500 => DiscoveryError::Unavailable,
        _ => DiscoveryError::InvalidResponse,
    }
}

fn transport_error(error: reqwest::Error) -> DiscoveryError {
    // reqwest::Error có thể giữ URL; chỉ trả category cố định.
    if error.is_timeout() {
        DiscoveryError::TimedOut
    } else {
        DiscoveryError::Unavailable
    }
}

async fn read_body(mut response: reqwest::Response) -> Result<Vec<u8>, DiscoveryError> {
    if response
        .content_length()
        .is_some_and(|size| size > MAX_RESPONSE_BYTES as u64)
    {
        return Err(DiscoveryError::InvalidResponse);
    }
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(transport_error)? {
        if chunk.len() > MAX_RESPONSE_BYTES - body.len() {
            return Err(DiscoveryError::InvalidResponse);
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}
