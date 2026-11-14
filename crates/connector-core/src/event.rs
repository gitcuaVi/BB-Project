//! `PlatformEvent` v1 (contracts/json-schema/platform-event.v1.schema.json). Mọi invariant của
//! schema được kiểm tra khi tạo và khi deserialize, nên một `PlatformEvent` luôn hợp lệ.

use crate::content::{EventContent, EventType, PlatformUser};
use crate::timestamp::UtcTimestamp;
use live_quiz_domain::{EventId, MonotonicMs, Platform, ValidationError};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::fmt;

pub const PLATFORM_EVENT_SCHEMA_VERSION: u32 = 1;
pub const MAX_EXTENSION_KEYS: usize = 32;
pub const MAX_EXTENSION_KEY_CHARS: usize = 64;

/// ID opaque của phòng LIVE / live chat.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct RoomId(String);

impl RoomId {
    pub fn new(value: impl Into<String>) -> Result<Self, ValidationError> {
        let value = value.into();
        check_chars("room_id", &value, 1, 256)?;
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for RoomId {
    type Error = ValidationError;
    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl From<RoomId> for String {
    fn from(id: RoomId) -> Self {
        id.0
    }
}

pub(crate) fn check_chars(
    field: &'static str,
    value: &str,
    min: usize,
    max: usize,
) -> Result<(), ValidationError> {
    let length = value.chars().count();
    if length < min {
        return Err(ValidationError::Empty { field });
    }
    if length > max {
        return Err(ValidationError::TooLong {
            field,
            max_chars: max,
        });
    }
    Ok(())
}

/// Field riêng của connector (≤ 32 key, key ≤ 64 ký tự). Game Engine không dùng để chấm.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Map<String, Value>", into = "Map<String, Value>")]
pub struct Extensions(Map<String, Value>);

impl Extensions {
    pub fn new(values: Map<String, Value>) -> Result<Self, ValidationError> {
        if values.len() > MAX_EXTENSION_KEYS {
            return Err(ValidationError::TooLong {
                field: "extensions",
                max_chars: MAX_EXTENSION_KEYS,
            });
        }
        for key in values.keys() {
            check_chars("extensions.key", key, 0, MAX_EXTENSION_KEY_CHARS)?;
        }
        Ok(Self(values))
    }

    pub fn as_map(&self) -> &Map<String, Value> {
        &self.0
    }
}

impl TryFrom<Map<String, Value>> for Extensions {
    type Error = ValidationError;
    fn try_from(values: Map<String, Value>) -> Result<Self, Self::Error> {
        Self::new(values)
    }
}

impl From<Extensions> for Map<String, Value> {
    fn from(extensions: Extensions) -> Self {
        extensions.0
    }
}

/// Event chung từ mọi nền tảng. `(platform, event_id)` là khóa dedup.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "PlatformEventRecord", into = "PlatformEventRecord")]
pub struct PlatformEvent {
    event_id: EventId,
    platform: Platform,
    room_id: RoomId,
    user: Option<PlatformUser>,
    content: EventContent,
    platform_created_at: Option<UtcTimestamp>,
    occurred_at: UtcTimestamp,
    local_received_at: MonotonicMs,
    extensions: Option<Extensions>,
}

/// Các field của một event trước khi validate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlatformEventParts {
    pub event_id: EventId,
    pub platform: Platform,
    pub room_id: RoomId,
    pub user: Option<PlatformUser>,
    pub content: EventContent,
    pub platform_created_at: Option<UtcTimestamp>,
    pub occurred_at: UtcTimestamp,
    pub local_received_at: MonotonicMs,
    pub extensions: Option<Extensions>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlatformEventError {
    Invalid(ValidationError),
    UnsupportedSchemaVersion(u32),
}

impl fmt::Display for PlatformEventError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(error) => write!(formatter, "invalid platform event: {error}"),
            Self::UnsupportedSchemaVersion(version) => {
                write!(formatter, "unsupported schema_version {version}")
            }
        }
    }
}

impl std::error::Error for PlatformEventError {}

impl From<ValidationError> for PlatformEventError {
    fn from(error: ValidationError) -> Self {
        Self::Invalid(error)
    }
}

impl PlatformEvent {
    /// `user` bắt buộc với mọi event trừ `connector_status`, và bị cấm ở `connector_status`.
    pub fn new(parts: PlatformEventParts) -> Result<Self, ValidationError> {
        parts.content.validate()?;
        let is_status = parts.content.event_type() == EventType::ConnectorStatus;
        match (is_status, parts.user.is_some()) {
            (true, true) => return Err(ValidationError::NotAllowed { field: "user" }),
            (false, false) => return Err(ValidationError::Missing { field: "user" }),
            _ => {}
        }
        Ok(Self {
            event_id: parts.event_id,
            platform: parts.platform,
            room_id: parts.room_id,
            user: parts.user,
            content: parts.content,
            platform_created_at: parts.platform_created_at,
            occurred_at: parts.occurred_at,
            local_received_at: parts.local_received_at,
            extensions: parts.extensions,
        })
    }

    pub fn event_id(&self) -> &EventId {
        &self.event_id
    }
    pub fn platform(&self) -> Platform {
        self.platform
    }
    pub fn room_id(&self) -> &RoomId {
        &self.room_id
    }
    pub fn event_type(&self) -> EventType {
        self.content.event_type()
    }
    pub fn user(&self) -> Option<&PlatformUser> {
        self.user.as_ref()
    }
    pub fn content(&self) -> &EventContent {
        &self.content
    }
    pub fn platform_created_at(&self) -> Option<&UtcTimestamp> {
        self.platform_created_at.as_ref()
    }
    pub fn occurred_at(&self) -> &UtcTimestamp {
        &self.occurred_at
    }
    /// Nguồn duy nhất cho cửa sổ đáp án và người nhanh nhất.
    pub fn local_received_at(&self) -> MonotonicMs {
        self.local_received_at
    }
    pub fn extensions(&self) -> Option<&Extensions> {
        self.extensions.as_ref()
    }

    /// Parse và validate JSON thô ở boundary.
    pub fn from_json(value: Value) -> Result<Self, PlatformEventError> {
        let version = value.get("schema_version").and_then(Value::as_u64);
        if let Some(version) =
            version.filter(|version| *version != u64::from(PLATFORM_EVENT_SCHEMA_VERSION))
        {
            return Err(PlatformEventError::UnsupportedSchemaVersion(
                u32::try_from(version).unwrap_or(u32::MAX),
            ));
        }
        let record: PlatformEventRecord =
            serde_json::from_value(value).map_err(|_| ValidationError::InvalidFormat {
                field: "platform_event",
            })?;
        Ok(Self::try_from(record)?)
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PlatformEventRecord {
    schema_version: SchemaVersion,
    event_id: EventId,
    platform: Platform,
    room_id: RoomId,
    event_type: EventType,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    user: Option<PlatformUser>,
    content: Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    platform_created_at: Option<UtcTimestamp>,
    occurred_at: UtcTimestamp,
    local_received_at_monotonic_ms: MonotonicMs,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    extensions: Option<Extensions>,
}

/// `schema_version` phải đúng bằng 1.
#[derive(Serialize, Deserialize, Clone, Copy)]
#[serde(try_from = "u32", into = "u32")]
struct SchemaVersion;

impl TryFrom<u32> for SchemaVersion {
    type Error = ValidationError;
    fn try_from(value: u32) -> Result<Self, Self::Error> {
        if value == PLATFORM_EVENT_SCHEMA_VERSION {
            Ok(Self)
        } else {
            Err(ValidationError::InvalidFormat {
                field: "schema_version",
            })
        }
    }
}

impl From<SchemaVersion> for u32 {
    fn from(_: SchemaVersion) -> Self {
        PLATFORM_EVENT_SCHEMA_VERSION
    }
}

impl TryFrom<PlatformEventRecord> for PlatformEvent {
    type Error = ValidationError;

    fn try_from(record: PlatformEventRecord) -> Result<Self, Self::Error> {
        let content = EventContent::from_json(record.event_type, record.content)?;
        Self::new(PlatformEventParts {
            event_id: record.event_id,
            platform: record.platform,
            room_id: record.room_id,
            user: record.user,
            content,
            platform_created_at: record.platform_created_at,
            occurred_at: record.occurred_at,
            local_received_at: record.local_received_at_monotonic_ms,
            extensions: record.extensions,
        })
    }
}

impl From<PlatformEvent> for PlatformEventRecord {
    fn from(event: PlatformEvent) -> Self {
        Self {
            schema_version: SchemaVersion,
            event_type: event.content.event_type(),
            content: event.content.to_json(),
            event_id: event.event_id,
            platform: event.platform,
            room_id: event.room_id,
            user: event.user,
            platform_created_at: event.platform_created_at,
            occurred_at: event.occurred_at,
            local_received_at_monotonic_ms: event.local_received_at,
            extensions: event.extensions,
        }
    }
}
