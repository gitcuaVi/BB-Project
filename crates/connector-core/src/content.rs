//! Nội dung theo event_type và các value object của PlatformEvent v1.

use crate::event::check_chars;
use live_quiz_domain::{AvatarUrl, DisplayName, UserId, ValidationError};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

pub const MAX_COMMENT_TEXT_CHARS: usize = 500;
pub const MAX_GIFT_NAME_CHARS: usize = 128;
pub const MAX_TIER_NAME_CHARS: usize = 128;
pub const MAX_COUNT_IN_EVENT: u32 = 1_000_000;
pub const MAX_ERROR_CODE_CHARS: usize = 64;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EventType {
    Comment,
    Gift,
    LikeBatch,
    Follow,
    Share,
    Join,
    Subscription,
    ConnectorStatus,
}

/// Sức khỏe connector theo contract `connector_health`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConnectorHealth {
    Connected,
    Degraded,
    Reconnecting,
    Unauthorized,
    Unsupported,
    Disconnected,
}

impl ConnectorHealth {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Connected => "connected",
            Self::Degraded => "degraded",
            Self::Reconnecting => "reconnecting",
            Self::Unauthorized => "unauthorized",
            Self::Unsupported => "unsupported",
            Self::Disconnected => "disconnected",
        }
    }
}

/// Người gửi; `platform_user_id` là định danh, `display_name` chỉ để hiển thị.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlatformUser {
    pub platform_user_id: UserId,
    pub display_name: DisplayName,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub avatar_url: Option<AvatarUrl>,
}

/// Mã lỗi ổn định dạng snake_case, ≤ 64 ký tự (không chứa message tự do hay secret).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct StatusErrorCode(String);

impl StatusErrorCode {
    pub fn new(value: impl Into<String>) -> Result<Self, ValidationError> {
        let value = value.into();
        let mut bytes = value.bytes();
        let starts_with_letter = bytes.next().is_some_and(|byte| byte.is_ascii_lowercase());
        let rest_valid =
            bytes.all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_');
        if starts_with_letter && rest_valid && value.len() <= MAX_ERROR_CODE_CHARS {
            Ok(Self(value))
        } else {
            Err(ValidationError::InvalidFormat {
                field: "error_code",
            })
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for StatusErrorCode {
    type Error = ValidationError;
    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl From<StatusErrorCode> for String {
    fn from(code: StatusErrorCode) -> Self {
        code.0
    }
}

/// Nội dung theo `event_type`. Text comment giữ nguyên văn (không trim).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EventContent {
    Comment {
        text: String,
    },
    Gift {
        gift_id: String,
        gift_name: String,
        gift_count: u32,
    },
    LikeBatch {
        like_count: u32,
    },
    Follow,
    Share,
    Join,
    Subscription {
        tier_name: Option<String>,
    },
    ConnectorStatus {
        status: ConnectorHealth,
        error_code: Option<StatusErrorCode>,
    },
}

impl EventContent {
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

    pub(crate) fn validate(&self) -> Result<(), ValidationError> {
        match self {
            Self::Comment { text } => check_chars("content.text", text, 1, MAX_COMMENT_TEXT_CHARS),
            Self::Gift {
                gift_id,
                gift_name,
                gift_count,
            } => {
                check_chars("content.gift_id", gift_id, 1, 256)?;
                check_chars("content.gift_name", gift_name, 1, MAX_GIFT_NAME_CHARS)?;
                check_count("content.gift_count", *gift_count)
            }
            Self::LikeBatch { like_count } => check_count("content.like_count", *like_count),
            Self::Subscription {
                tier_name: Some(tier),
            } => check_chars("content.tier_name", tier, 1, MAX_TIER_NAME_CHARS),
            Self::Follow
            | Self::Share
            | Self::Join
            | Self::Subscription { tier_name: None }
            | Self::ConnectorStatus { .. } => Ok(()),
        }
    }

    pub(crate) fn to_json(&self) -> Value {
        let mut object = Map::new();
        match self {
            Self::Comment { text } => {
                object.insert("text".into(), Value::from(text.as_str()));
            }
            Self::Gift {
                gift_id,
                gift_name,
                gift_count,
            } => {
                object.insert("gift_id".into(), Value::from(gift_id.as_str()));
                object.insert("gift_name".into(), Value::from(gift_name.as_str()));
                object.insert("gift_count".into(), Value::from(*gift_count));
            }
            Self::LikeBatch { like_count } => {
                object.insert("like_count".into(), Value::from(*like_count));
            }
            Self::Subscription { tier_name } => {
                if let Some(tier) = tier_name {
                    object.insert("tier_name".into(), Value::from(tier.as_str()));
                }
            }
            Self::ConnectorStatus { status, error_code } => {
                object.insert("status".into(), Value::from(status.as_str()));
                if let Some(code) = error_code {
                    object.insert("error_code".into(), Value::from(code.as_str()));
                }
            }
            Self::Follow | Self::Share | Self::Join => {}
        }
        Value::Object(object)
    }

    pub(crate) fn from_json(
        event_type: EventType,
        content: Value,
    ) -> Result<Self, ValidationError> {
        let invalid = |_| ValidationError::InvalidFormat { field: "content" };
        let content = match event_type {
            EventType::Comment => {
                let raw: CommentRaw = serde_json::from_value(content).map_err(invalid)?;
                Self::Comment { text: raw.text }
            }
            EventType::Gift => {
                let raw: GiftRaw = serde_json::from_value(content).map_err(invalid)?;
                Self::Gift {
                    gift_id: raw.gift_id,
                    gift_name: raw.gift_name,
                    gift_count: raw.gift_count,
                }
            }
            EventType::LikeBatch => {
                let raw: LikeBatchRaw = serde_json::from_value(content).map_err(invalid)?;
                Self::LikeBatch {
                    like_count: raw.like_count,
                }
            }
            EventType::Subscription => {
                let raw: SubscriptionRaw = serde_json::from_value(content).map_err(invalid)?;
                Self::Subscription {
                    tier_name: raw.tier_name,
                }
            }
            EventType::ConnectorStatus => {
                let raw: StatusRaw = serde_json::from_value(content).map_err(invalid)?;
                Self::ConnectorStatus {
                    status: raw.status,
                    error_code: raw.error_code,
                }
            }
            EventType::Follow | EventType::Share | EventType::Join => {
                let _: EmptyRaw = serde_json::from_value(content).map_err(invalid)?;
                match event_type {
                    EventType::Follow => Self::Follow,
                    EventType::Share => Self::Share,
                    _ => Self::Join,
                }
            }
        };
        content.validate()?;
        Ok(content)
    }
}

fn check_count(field: &'static str, value: u32) -> Result<(), ValidationError> {
    if (1..=MAX_COUNT_IN_EVENT).contains(&value) {
        Ok(())
    } else {
        Err(ValidationError::OutOfRange {
            field,
            min: 1,
            max: u64::from(MAX_COUNT_IN_EVENT),
            actual: i128::from(value),
        })
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CommentRaw {
    text: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GiftRaw {
    gift_id: String,
    gift_name: String,
    gift_count: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LikeBatchRaw {
    like_count: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SubscriptionRaw {
    #[serde(default)]
    tier_name: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StatusRaw {
    status: ConnectorHealth,
    #[serde(default)]
    error_code: Option<StatusErrorCode>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EmptyRaw {}
