use std::fmt;

/// Lỗi OBS có kiểu. Không chứa mật khẩu, challenge hay nội dung phản hồi.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ObsError {
    /// Endpoint không phải loopback hoặc cấu hình không hợp lệ.
    InvalidConfiguration,
    /// Không mở được kết nối (OBS chưa chạy hoặc WebSocket server tắt).
    Unreachable,
    /// OBS yêu cầu mật khẩu nhưng chưa cấu hình.
    AuthRequired,
    /// Mật khẩu bị OBS từ chối.
    AuthFailed,
    Timeout,
    /// OBS đóng kết nối.
    Closed,
    /// Phản hồi không đúng giao thức hoặc vượt giới hạn.
    Protocol,
    /// OBS từ chối request; `code` theo `RequestStatus` của OBS WebSocket v5.
    Rejected {
        code: u16,
    },
}

impl ObsError {
    /// Mã ổn định cho UI và log.
    pub fn code(&self) -> &'static str {
        match self {
            Self::InvalidConfiguration => "obs_invalid_configuration",
            Self::Unreachable => "obs_unreachable",
            Self::AuthRequired => "obs_auth_required",
            Self::AuthFailed => "obs_auth_failed",
            Self::Timeout => "obs_timeout",
            Self::Closed => "obs_closed",
            Self::Protocol => "obs_protocol",
            Self::Rejected { .. } => "obs_request_rejected",
        }
    }
}

impl fmt::Display for ObsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Rejected { code } => write!(f, "{} (code {code})", self.code()),
            _ => f.write_str(self.code()),
        }
    }
}

impl std::error::Error for ObsError {}
