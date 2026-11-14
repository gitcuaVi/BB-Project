//! Trait mà mọi connector nền tảng implement. Game Engine chỉ thấy trait này và `PlatformEvent`,
//! nên mock/simulator thay được connector thật mà Engine không đổi code.

use crate::capabilities::ConnectorCapabilities;
use crate::content::ConnectorHealth;
use crate::error::ConnectorError;
use crate::normalize::InboundEvent;
use live_quiz_domain::{Platform, ValidationError};
use std::future::Future;

pub const MAX_LIVE_REFERENCE_CHARS: usize = 256;
pub const MAX_RESUME_CURSOR_CHARS: usize = 4096;

macro_rules! opaque_text {
    ($(#[$meta:meta])* $name:ident, $field:literal, $max:expr) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq, Eq, Hash)]
        pub struct $name(String);

        impl $name {
            pub fn new(value: impl Into<String>) -> Result<Self, ValidationError> {
                let value = value.into();
                crate::event::check_chars($field, &value, 1, $max)?;
                Ok(Self(value))
            }

            pub fn as_str(&self) -> &str {
                &self.0
            }
        }
    };
}

opaque_text!(
    /// Định danh buổi live trên nền tảng (broadcast ID, room ID...). Opaque với core.
    LiveReference,
    "live_reference",
    MAX_LIVE_REFERENCE_CHARS
);
opaque_text!(
    /// Vị trí resume do nền tảng cấp (page token, offset...). Opaque với core; được persist qua
    /// `CursorCheckpoint` để reconnect không mất event.
    ResumeCursor,
    "resume_cursor",
    MAX_RESUME_CURSOR_CHARS
);

/// Một lô event đã map, kèm cursor trỏ tới ngay sau lô (nếu nền tảng có resume).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InboundBatch {
    pub events: Vec<InboundEvent>,
    pub cursor: Option<ResumeCursor>,
}

/// Connector của một nền tảng.
///
/// - Pull model: Engine gọi `next_batch` khi sẵn sàng, nên backpressure tự nhiên (thay cho
///   `subscribe(handler)` trong kế hoạch tổng mục 6.3).
/// - At-least-once: sau reconnect, connector có thể gửi lại event đã gửi. `event_id` phải ổn định
///   để Engine dedup theo `(platform, event_id)`. Engine là nơi duy nhất dedup.
/// - Lỗi nền tảng phải được chuyển thành `ConnectorError` với code ổn định.
/// - Credential do adapter tự lấy từ credential vault khi khởi tạo; không đi qua trait.
pub trait PlatformConnector {
    fn platform(&self) -> Platform;

    fn capabilities(&self) -> ConnectorCapabilities;

    fn health(&self) -> ConnectorHealth;

    /// Kết nối tới buổi live; `resume_from` là cursor đã commit gần nhất (reconnect).
    fn connect(
        &mut self,
        live: &LiveReference,
        resume_from: Option<&ResumeCursor>,
    ) -> impl Future<Output = Result<(), ConnectorError>> + Send;

    /// Chờ lô event kế tiếp. Lô rỗng hợp lệ (heartbeat).
    fn next_batch(&mut self) -> impl Future<Output = Result<InboundBatch, ConnectorError>> + Send;

    /// Ngắt kết nối; idempotent.
    fn disconnect(&mut self) -> impl Future<Output = ()> + Send;
}
