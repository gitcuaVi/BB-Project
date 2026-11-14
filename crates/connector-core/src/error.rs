//! Error code ổn định của connector. Lỗi của SDK/HTTP nền tảng phải được adapter chuyển thành
//! `ConnectorError` trước khi đi vào core; logic chỉ dựa vào `code`, không dựa vào message.

use crate::content::{ConnectorHealth, EventContent, StatusErrorCode};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ConnectorErrorCode {
    /// Token/credential bị từ chối; người dùng phải kết nối lại.
    Unauthorized,
    CredentialsExpired,
    QuotaExceeded,
    RateLimited,
    NetworkUnavailable,
    StreamClosed,
    LiveNotFound,
    LiveEnded,
    /// Nền tảng không cho phép tính năng này với tài khoản/room hiện tại.
    Unsupported,
    /// API nền tảng thay đổi không tương thích; cần kill switch hoặc cập nhật connector.
    PlatformChanged,
    PayloadInvalid,
    Internal,
}

impl ConnectorErrorCode {
    pub const ALL: [Self; 12] = [
        Self::Unauthorized,
        Self::CredentialsExpired,
        Self::QuotaExceeded,
        Self::RateLimited,
        Self::NetworkUnavailable,
        Self::StreamClosed,
        Self::LiveNotFound,
        Self::LiveEnded,
        Self::Unsupported,
        Self::PlatformChanged,
        Self::PayloadInvalid,
        Self::Internal,
    ];

    /// Mã snake_case dùng trong `connector_status.error_code`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unauthorized => "unauthorized",
            Self::CredentialsExpired => "credentials_expired",
            Self::QuotaExceeded => "quota_exceeded",
            Self::RateLimited => "rate_limited",
            Self::NetworkUnavailable => "network_unavailable",
            Self::StreamClosed => "stream_closed",
            Self::LiveNotFound => "live_not_found",
            Self::LiveEnded => "live_ended",
            Self::Unsupported => "unsupported",
            Self::PlatformChanged => "platform_changed",
            Self::PayloadInvalid => "payload_invalid",
            Self::Internal => "internal",
        }
    }

    /// Lỗi tạm thời: reconnect với backoff. Lỗi khác cần người dùng hoặc bản cập nhật.
    pub fn is_retryable(self) -> bool {
        matches!(
            self,
            Self::QuotaExceeded
                | Self::RateLimited
                | Self::NetworkUnavailable
                | Self::StreamClosed
                | Self::PayloadInvalid
                | Self::Internal
        )
    }

    /// Health hiển thị khi lỗi này làm mất kết nối.
    pub fn health_on_failure(self) -> ConnectorHealth {
        match self {
            Self::Unauthorized | Self::CredentialsExpired => ConnectorHealth::Unauthorized,
            Self::Unsupported | Self::PlatformChanged => ConnectorHealth::Unsupported,
            Self::LiveNotFound | Self::LiveEnded => ConnectorHealth::Disconnected,
            Self::QuotaExceeded
            | Self::RateLimited
            | Self::NetworkUnavailable
            | Self::StreamClosed
            | Self::PayloadInvalid
            | Self::Internal => ConnectorHealth::Reconnecting,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConnectorError {
    pub code: ConnectorErrorCode,
    /// Gợi ý chờ của nền tảng (Retry-After, quota reset), nếu có.
    pub retry_after_ms: Option<u64>,
    /// Mô tả cho log. Không chứa token, header Authorization hay raw chat.
    pub detail: Option<String>,
}

impl ConnectorError {
    pub fn new(code: ConnectorErrorCode) -> Self {
        Self {
            code,
            retry_after_ms: None,
            detail: None,
        }
    }

    pub fn with_retry_after(mut self, retry_after_ms: u64) -> Self {
        self.retry_after_ms = Some(retry_after_ms);
        self
    }

    pub fn with_detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    /// Nội dung `connector_status` báo lỗi này cho Engine/Studio.
    pub fn status_content(&self) -> EventContent {
        EventContent::ConnectorStatus {
            status: self.code.health_on_failure(),
            error_code: StatusErrorCode::new(self.code.as_str()).ok(),
        }
    }
}

impl fmt::Display for ConnectorError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.detail {
            Some(detail) => write!(
                formatter,
                "connector error {}: {detail}",
                self.code.as_str()
            ),
            None => write!(formatter, "connector error {}", self.code.as_str()),
        }
    }
}

impl std::error::Error for ConnectorError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_code_is_a_valid_status_error_code() {
        for code in ConnectorErrorCode::ALL {
            assert!(
                StatusErrorCode::new(code.as_str()).is_ok(),
                "{}",
                code.as_str()
            );
        }
    }

    #[test]
    fn codes_are_unique() {
        let mut codes: Vec<&str> = ConnectorErrorCode::ALL
            .iter()
            .map(|code| code.as_str())
            .collect();
        codes.sort_unstable();
        codes.dedup();
        assert_eq!(codes.len(), ConnectorErrorCode::ALL.len());
    }

    #[test]
    fn credential_problems_are_not_retried() {
        assert!(!ConnectorErrorCode::Unauthorized.is_retryable());
        assert_eq!(
            ConnectorErrorCode::Unauthorized.health_on_failure(),
            ConnectorHealth::Unauthorized
        );
        assert!(ConnectorErrorCode::NetworkUnavailable.is_retryable());
        assert_eq!(
            ConnectorErrorCode::NetworkUnavailable.health_on_failure(),
            ConnectorHealth::Reconnecting
        );
    }
}
