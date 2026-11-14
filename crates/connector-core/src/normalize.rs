//! Raw event → `PlatformEvent`. Connector chỉ map dữ liệu nền tảng vào `InboundEvent`; core áp
//! cùng một bộ quy tắc identity, timestamp và giới hạn kích thước cho mọi nền tảng.
//!
//! - Field chỉ để hiển thị (display name, tên quà, tier) quá dài → cắt theo code point và ghi
//!   `Adjustment`.
//! - Field optional sai định dạng (avatar, platform timestamp, extensions) → bỏ và ghi `Adjustment`.
//! - Comment text không bao giờ bị cắt hay trim: quá dài/rỗng → loại cả event, vì cắt sẽ đổi đáp án.
//! - Thiếu định danh (event_id, platform_user_id) → loại event.

use crate::capabilities::ConnectorCapabilities;
use crate::content::{
    ConnectorHealth, EventContent, EventType, MAX_COMMENT_TEXT_CHARS, MAX_COUNT_IN_EVENT,
    MAX_GIFT_NAME_CHARS, MAX_TIER_NAME_CHARS, PlatformUser, StatusErrorCode,
};
use crate::event::{Extensions, PlatformEvent, PlatformEventParts, RoomId};
use crate::timestamp::UtcTimestamp;
use live_quiz_domain::{
    AvatarUrl, DisplayName, EventId, MonotonicMs, Platform, UserId, ValidationError,
};
use serde_json::{Map, Value};
use std::fmt;

const MAX_DISPLAY_NAME_CHARS: usize = 128;

/// Người gửi như nền tảng cung cấp, chưa kiểm tra.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InboundUser {
    /// ID ổn định của nền tảng (YouTube channel ID...). Không bao giờ là display name.
    pub platform_user_id: String,
    pub display_name: String,
    pub avatar_url: Option<String>,
}

/// Nội dung như nền tảng cung cấp, chưa kiểm tra.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InboundContent {
    Comment {
        text: String,
    },
    Gift {
        gift_id: String,
        gift_name: String,
        gift_count: u64,
    },
    LikeBatch {
        like_count: u64,
    },
    Follow,
    Share,
    Join,
    Subscription {
        tier_name: Option<String>,
    },
    ConnectorStatus {
        status: ConnectorHealth,
        error_code: Option<String>,
    },
}

impl InboundContent {
    pub fn event_type(&self) -> EventType {
        match self {
            Self::Comment { .. } => EventType::Comment,
            Self::Gift { .. } => EventType::Gift,
            Self::LikeBatch { .. } => EventType::LikeBatch,
            Self::Follow => EventType::Follow,
            Self::Share => EventType::Share,
            Self::Join => EventType::Join,
            Self::Subscription { .. } => EventType::Subscription,
            Self::ConnectorStatus { .. } => EventType::ConnectorStatus,
        }
    }
}

/// Event mà connector map từ payload nền tảng.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InboundEvent {
    /// ID do nền tảng cấp, hoặc connector sinh ổn định (cùng payload → cùng ID).
    pub event_id: String,
    pub room_id: String,
    pub user: Option<InboundUser>,
    pub content: InboundContent,
    /// UTC ISO-8601 nền tảng ghi nhận, nếu có.
    pub platform_created_at: Option<String>,
    pub extensions: Option<Map<String, Value>>,
}

/// Thời điểm runtime nhận event, do Engine/adapter đóng dấu ngay khi nhận (trước khi xử lý).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReceiveStamp {
    /// Đồng hồ hệ thống UTC, chỉ để audit.
    pub occurred_at: UtcTimestamp,
    /// Monotonic clock: nguồn duy nhất cho cửa sổ đáp án và người nhanh nhất.
    pub local_received_at: MonotonicMs,
}

/// Điều chỉnh không làm mất event; dùng cho metrics/log.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Adjustment {
    DisplayNameTruncated,
    AvatarDropped,
    GiftNameTruncated,
    TierNameTruncated,
    PlatformTimestampDropped,
    ExtensionsDropped,
    StatusErrorCodeDropped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RejectionReason {
    InvalidEventId,
    InvalidRoomId,
    MissingUser,
    UserNotAllowed,
    InvalidUserId,
    EmptyComment,
    CommentTooLong,
    InvalidGift,
    CountOutOfRange,
    /// Connector phát event mà nó không khai trong capability: lỗi connector.
    UndeclaredCapability,
}

impl RejectionReason {
    pub fn code(self) -> &'static str {
        match self {
            Self::InvalidEventId => "invalid_event_id",
            Self::InvalidRoomId => "invalid_room_id",
            Self::MissingUser => "missing_user",
            Self::UserNotAllowed => "user_not_allowed",
            Self::InvalidUserId => "invalid_user_id",
            Self::EmptyComment => "empty_comment",
            Self::CommentTooLong => "comment_too_long",
            Self::InvalidGift => "invalid_gift",
            Self::CountOutOfRange => "count_out_of_range",
            Self::UndeclaredCapability => "undeclared_capability",
        }
    }
}

impl fmt::Display for RejectionReason {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.code())
    }
}

impl std::error::Error for RejectionReason {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NormalizedEvent {
    pub event: PlatformEvent,
    pub adjustments: Vec<Adjustment>,
}

/// Bối cảnh cố định của một connector.
#[derive(Debug, Clone, Copy)]
pub struct NormalizationContext {
    pub platform: Platform,
    pub capabilities: ConnectorCapabilities,
}

pub fn normalize_event(
    context: NormalizationContext,
    inbound: InboundEvent,
    stamp: ReceiveStamp,
) -> Result<NormalizedEvent, RejectionReason> {
    let event_type = inbound.content.event_type();
    if !context.capabilities.supports(event_type) {
        return Err(RejectionReason::UndeclaredCapability);
    }
    let mut adjustments = Vec::new();
    let event_id = EventId::new(inbound.event_id).map_err(|_| RejectionReason::InvalidEventId)?;
    let room_id = RoomId::new(inbound.room_id).map_err(|_| RejectionReason::InvalidRoomId)?;
    let user = normalize_user(
        event_type,
        inbound.user,
        context.capabilities,
        &mut adjustments,
    )?;
    let content = normalize_content(inbound.content, &mut adjustments)?;
    let platform_created_at = inbound.platform_created_at.and_then(|value| {
        let parsed = UtcTimestamp::parse(value).ok();
        if parsed.is_none() {
            adjustments.push(Adjustment::PlatformTimestampDropped);
        }
        parsed
    });
    let extensions = inbound.extensions.and_then(|values| {
        let parsed = Extensions::new(values).ok();
        if parsed.is_none() {
            adjustments.push(Adjustment::ExtensionsDropped);
        }
        parsed
    });
    let event = PlatformEvent::new(PlatformEventParts {
        event_id,
        platform: context.platform,
        room_id,
        user,
        content,
        platform_created_at,
        occurred_at: stamp.occurred_at,
        local_received_at: stamp.local_received_at,
        extensions,
    })
    .map_err(map_unexpected)?;
    Ok(NormalizedEvent { event, adjustments })
}

/// Các kiểm tra phía trên đã bao mọi invariant của `PlatformEvent::new`; nếu vẫn lỗi thì coi là
/// event không hợp lệ thay vì panic.
fn map_unexpected(error: ValidationError) -> RejectionReason {
    match error {
        ValidationError::Missing { field: "user" } => RejectionReason::MissingUser,
        ValidationError::NotAllowed { field: "user" } => RejectionReason::UserNotAllowed,
        _ => RejectionReason::InvalidEventId,
    }
}

fn normalize_user(
    event_type: EventType,
    user: Option<InboundUser>,
    capabilities: ConnectorCapabilities,
    adjustments: &mut Vec<Adjustment>,
) -> Result<Option<PlatformUser>, RejectionReason> {
    let is_status = event_type == EventType::ConnectorStatus;
    let user = match (is_status, user) {
        (true, None) => return Ok(None),
        (true, Some(_)) => return Err(RejectionReason::UserNotAllowed),
        (false, None) => return Err(RejectionReason::MissingUser),
        (false, Some(user)) => user,
    };
    let platform_user_id =
        UserId::new(user.platform_user_id).map_err(|_| RejectionReason::InvalidUserId)?;
    let display_name = truncate_chars(
        &user.display_name,
        MAX_DISPLAY_NAME_CHARS,
        Adjustment::DisplayNameTruncated,
        adjustments,
    );
    let display_name =
        DisplayName::new(display_name).map_err(|_| RejectionReason::InvalidUserId)?;
    let avatar_url = match user.avatar_url {
        Some(url) if capabilities.avatars => {
            let parsed = AvatarUrl::new(url).ok();
            if parsed.is_none() {
                adjustments.push(Adjustment::AvatarDropped);
            }
            parsed
        }
        Some(_) => {
            adjustments.push(Adjustment::AvatarDropped);
            None
        }
        None => None,
    };
    Ok(Some(PlatformUser {
        platform_user_id,
        display_name,
        avatar_url,
    }))
}

fn normalize_content(
    content: InboundContent,
    adjustments: &mut Vec<Adjustment>,
) -> Result<EventContent, RejectionReason> {
    Ok(match content {
        InboundContent::Comment { text } => {
            let length = text.chars().count();
            if length == 0 {
                return Err(RejectionReason::EmptyComment);
            }
            if length > MAX_COMMENT_TEXT_CHARS {
                return Err(RejectionReason::CommentTooLong);
            }
            EventContent::Comment { text }
        }
        InboundContent::Gift {
            gift_id,
            gift_name,
            gift_count,
        } => {
            if gift_id.is_empty() || gift_id.chars().count() > 256 || gift_name.is_empty() {
                return Err(RejectionReason::InvalidGift);
            }
            let gift_name = truncate_chars(
                &gift_name,
                MAX_GIFT_NAME_CHARS,
                Adjustment::GiftNameTruncated,
                adjustments,
            );
            EventContent::Gift {
                gift_id,
                gift_name,
                gift_count: checked_count(gift_count)?,
            }
        }
        InboundContent::LikeBatch { like_count } => EventContent::LikeBatch {
            like_count: checked_count(like_count)?,
        },
        InboundContent::Follow => EventContent::Follow,
        InboundContent::Share => EventContent::Share,
        InboundContent::Join => EventContent::Join,
        InboundContent::Subscription { tier_name } => EventContent::Subscription {
            tier_name: tier_name.filter(|tier| !tier.is_empty()).map(|tier| {
                truncate_chars(
                    &tier,
                    MAX_TIER_NAME_CHARS,
                    Adjustment::TierNameTruncated,
                    adjustments,
                )
            }),
        },
        InboundContent::ConnectorStatus { status, error_code } => EventContent::ConnectorStatus {
            status,
            error_code: error_code.and_then(|code| {
                let parsed = StatusErrorCode::new(code).ok();
                if parsed.is_none() {
                    adjustments.push(Adjustment::StatusErrorCodeDropped);
                }
                parsed
            }),
        },
    })
}

fn checked_count(value: u64) -> Result<u32, RejectionReason> {
    u32::try_from(value)
        .ok()
        .filter(|count| (1..=MAX_COUNT_IN_EVENT).contains(count))
        .ok_or(RejectionReason::CountOutOfRange)
}

fn truncate_chars(
    value: &str,
    max_chars: usize,
    adjustment: Adjustment,
    adjustments: &mut Vec<Adjustment>,
) -> String {
    if value.chars().count() <= max_chars {
        return value.to_owned();
    }
    adjustments.push(adjustment);
    value.chars().take(max_chars).collect()
}
