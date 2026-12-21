//! YouTube Live chat connector (09). Implement `PlatformConnector` trên port `ChatTransport`:
//! transport thật (`liveChatMessages.streamList` + OAuth, 09.01–09.03) cần credential nên được
//! cắm sau; mapping, resume bằng page token, error mapping và diagnostics nằm ở đây.
pub mod chat_transport;
pub mod discovery;
pub mod mapping;
pub mod oauth;
pub mod runner;

use live_quiz_connector_core::{
    ConnectorCapabilities, ConnectorError, ConnectorErrorCode, ConnectorHealth, InboundBatch,
    LiveReference, PlatformConnector, ResumeCursor,
};
use live_quiz_domain::Platform;
use mapping::{Mapped, MessagePage, map_message};
use std::future::Future;

/// Lỗi transport trước khi map sang `ConnectorErrorCode`. Không chứa token hay body raw.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransportError {
    /// HTTP status, `None` khi lỗi mạng/DNS/TLS.
    pub status: Option<u16>,
    /// `error.errors[0].reason` của YouTube API, nếu có.
    pub reason: Option<String>,
    pub retry_after_ms: Option<u64>,
}

impl std::fmt::Display for TransportError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match (self.status, &self.reason) {
            (Some(status), Some(reason)) => {
                write!(formatter, "youtube status={status} reason={reason}")
            }
            (Some(status), None) => write!(formatter, "youtube status={status}"),
            (None, _) => formatter.write_str("youtube network error"),
        }
    }
}

impl std::error::Error for TransportError {}

/// Một lần lấy trang message: `page_token = None` là đầu luồng.
pub trait ChatTransport: Send {
    fn fetch(
        &mut self,
        live_chat_id: &str,
        page_token: Option<&str>,
    ) -> impl Future<Output = Result<serde_json::Value, TransportError>> + Send;
}

/// Những gì connector YouTube phát ra. Dùng để dựng ingress mà chưa cần có transport.
pub fn youtube_capabilities() -> ConnectorCapabilities {
    ConnectorCapabilities {
        comments: true,
        gifts: true,
        subscriptions: true,
        avatars: true,
        platform_timestamps: true,
        resume: true,
        ..ConnectorCapabilities::default()
    }
}

/// Map lỗi HTTP/reason của YouTube Data API sang code ổn định của connector-core.
pub fn map_transport_error(error: &TransportError) -> ConnectorError {
    let reason = error.reason.as_deref().unwrap_or_default();
    let code = match (error.status, reason) {
        (None, _) => ConnectorErrorCode::NetworkUnavailable,
        // Phản hồi không đọc được hoặc quá lớn: API đổi dạng, không phải lỗi tạm thời.
        (_, "invalidResponse") => ConnectorErrorCode::PlatformChanged,
        (_, "quotaExceeded" | "dailyLimitExceeded") => ConnectorErrorCode::QuotaExceeded,
        (_, "rateLimitExceeded" | "userRateLimitExceeded") | (Some(429), _) => {
            ConnectorErrorCode::RateLimited
        }
        (_, "liveChatEnded") => ConnectorErrorCode::LiveEnded,
        (_, "liveChatNotFound") | (Some(404), _) => ConnectorErrorCode::LiveNotFound,
        (_, "liveChatDisabled" | "forbidden" | "insufficientPermissions") => {
            ConnectorErrorCode::Unsupported
        }
        (Some(401), _) | (_, "authError" | "invalidCredentials") => {
            ConnectorErrorCode::Unauthorized
        }
        (Some(403), _) => ConnectorErrorCode::Unsupported,
        (Some(400), _) => ConnectorErrorCode::PlatformChanged,
        (Some(status), _) if status >= 500 => ConnectorErrorCode::NetworkUnavailable,
        (Some(_), _) => ConnectorErrorCode::Internal,
    };
    let mapped = ConnectorError::new(code).with_detail(format!(
        "youtube status={} reason={}",
        error
            .status
            .map_or_else(|| "network".to_owned(), |s| s.to_string()),
        if reason.is_empty() { "none" } else { reason }
    ));
    match error.retry_after_ms {
        Some(retry) => mapped.with_retry_after(retry),
        None => mapped,
    }
}

/// Field cho Studio health/quota (09.04). Không chứa token, chat ID hay nội dung chat.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct YouTubeDiagnostics {
    pub pages_fetched: u64,
    pub events_mapped: u64,
    /// Message loại không dùng cho game (xóa, ban, poll...).
    pub messages_ignored: u64,
    pub last_error: Option<ConnectorErrorCode>,
    /// Lỗi quota/rate gần nhất: Studio hiển thị và gợi ý chờ.
    pub quota_errors: u64,
    pub suggested_poll_interval_ms: Option<u64>,
}

pub struct YouTubeConnector<T> {
    transport: T,
    live_chat_id: Option<String>,
    page_token: Option<String>,
    health: ConnectorHealth,
    ended: bool,
    diagnostics: YouTubeDiagnostics,
}
impl<T> std::fmt::Debug for YouTubeConnector<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("YouTubeConnector")
            .field("health", &self.health)
            .field("diagnostics", &self.diagnostics)
            .finish_non_exhaustive()
    }
}

impl<T: ChatTransport> YouTubeConnector<T> {
    pub fn new(transport: T) -> Self {
        Self {
            transport,
            live_chat_id: None,
            page_token: None,
            health: ConnectorHealth::Disconnected,
            ended: false,
            diagnostics: YouTubeDiagnostics::default(),
        }
    }

    pub fn diagnostics(&self) -> &YouTubeDiagnostics {
        &self.diagnostics
    }

    fn fail(&mut self, error: ConnectorError) -> ConnectorError {
        self.health = error.code.health_on_failure();
        self.diagnostics.last_error = Some(error.code);
        if matches!(
            error.code,
            ConnectorErrorCode::QuotaExceeded | ConnectorErrorCode::RateLimited
        ) {
            self.diagnostics.quota_errors = self.diagnostics.quota_errors.saturating_add(1);
        }
        error
    }
}

impl<T: ChatTransport> PlatformConnector for YouTubeConnector<T> {
    fn platform(&self) -> Platform {
        Platform::Youtube
    }

    fn capabilities(&self) -> ConnectorCapabilities {
        youtube_capabilities()
    }

    fn health(&self) -> ConnectorHealth {
        self.health
    }

    /// `live` là liveChatId (lấy từ broadcast ở 09.02); `resume_from` là page token đã commit.
    fn connect(
        &mut self,
        live: &LiveReference,
        resume_from: Option<&ResumeCursor>,
    ) -> impl Future<Output = Result<(), ConnectorError>> + Send {
        self.live_chat_id = Some(live.as_str().to_owned());
        self.page_token = resume_from.map(|cursor| cursor.as_str().to_owned());
        self.ended = false;
        self.health = ConnectorHealth::Connected;
        std::future::ready(Ok(()))
    }

    async fn next_batch(&mut self) -> Result<InboundBatch, ConnectorError> {
        if self.ended {
            return Err(self.fail(ConnectorError::new(ConnectorErrorCode::LiveEnded)));
        }
        let Some(chat_id) = self.live_chat_id.clone() else {
            return Err(self.fail(ConnectorError::new(ConnectorErrorCode::StreamClosed)));
        };
        let raw = match self
            .transport
            .fetch(&chat_id, self.page_token.as_deref())
            .await
        {
            Ok(raw) => raw,
            Err(error) => return Err(self.fail(map_transport_error(&error))),
        };
        let page: MessagePage = match serde_json::from_value(raw) {
            Ok(page) => page,
            // Shape đổi không tương thích: cần cập nhật connector, không retry mù.
            Err(_) => {
                return Err(self.fail(
                    ConnectorError::new(ConnectorErrorCode::PlatformChanged)
                        .with_detail("youtube page did not match liveChatMessageListResponse"),
                ));
            }
        };
        self.diagnostics.pages_fetched = self.diagnostics.pages_fetched.saturating_add(1);
        self.diagnostics.suggested_poll_interval_ms = page.polling_interval_millis;
        let mut events = Vec::with_capacity(page.items.len());
        for message in &page.items {
            match map_message(message) {
                Mapped::Event(event) => events.push(event),
                Mapped::ChatEnded(event) => {
                    self.ended = true;
                    events.push(event);
                }
                Mapped::Ignored => {
                    self.diagnostics.messages_ignored =
                        self.diagnostics.messages_ignored.saturating_add(1);
                }
            }
        }
        if page.offline_at.is_some() {
            self.ended = true;
        }
        self.diagnostics.events_mapped = self
            .diagnostics
            .events_mapped
            .saturating_add(events.len() as u64);
        // Token mới chỉ thay khi nền tảng cấp; giữ token cũ để retry đúng vị trí.
        if let Some(next) = &page.next_page_token {
            self.page_token = Some(next.clone());
        }
        let cursor = self
            .page_token
            .as_deref()
            .and_then(|token| ResumeCursor::new(token).ok());
        self.health = if self.ended {
            ConnectorHealth::Disconnected
        } else {
            ConnectorHealth::Connected
        };
        Ok(InboundBatch { events, cursor })
    }

    fn disconnect(&mut self) -> impl Future<Output = ()> + Send {
        self.live_chat_id = None;
        self.health = ConnectorHealth::Disconnected;
        std::future::ready(())
    }
}
