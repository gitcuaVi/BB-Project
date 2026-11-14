//! Connector Core: ranh giới giữa nền tảng livestream và Game Engine.
//!
//! - `PlatformEvent` v1 là contract chung; mọi invariant được kiểm tra khi tạo/deserialize.
//! - `PlatformConnector` là trait duy nhất Engine dùng; connector chỉ map payload nền tảng vào
//!   `InboundEvent`, core normalize bằng cùng quy tắc cho mọi nền tảng.
//! - Reconnect/backoff và cursor checkpoint là pure, adapter tự chờ và tự persist.
//! - Engine là nơi duy nhất dedup theo `(platform, event_id)`; connector đảm bảo at-least-once.
//!
//! Không phụ thuộc SDK/HTTP của nền tảng cụ thể.

pub mod capabilities;
pub mod conformance;
pub mod connector;
pub mod content;
pub mod error;
pub mod event;
pub mod normalize;
pub mod reliability;
pub mod timestamp;

pub use capabilities::ConnectorCapabilities;
pub use connector::{InboundBatch, LiveReference, PlatformConnector, ResumeCursor};
pub use content::{ConnectorHealth, EventContent, EventType, PlatformUser, StatusErrorCode};
pub use error::{ConnectorError, ConnectorErrorCode};
pub use event::{Extensions, PlatformEvent, PlatformEventError, PlatformEventParts, RoomId};
pub use normalize::{
    Adjustment, InboundContent, InboundEvent, InboundUser, NormalizationContext, NormalizedEvent,
    ReceiveStamp, RejectionReason, normalize_event,
};
pub use reliability::{BackoffPolicy, CursorCheckpoint, ReconnectDecision, ReconnectSupervisor};
pub use timestamp::UtcTimestamp;
