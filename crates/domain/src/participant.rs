//! Người chơi. Định danh là `(platform, platform_user_id)`; display name chỉ để hiển thị.

use crate::error::{ValidationError, check_text_length};
use crate::ids::UserId;
use serde::{Deserialize, Serialize};

pub const MAX_DISPLAY_NAME_CHARS: usize = 128;
pub const MAX_URL_CHARS: usize = 2048;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Platform {
    Youtube,
    Tiktok,
    /// Chỉ dùng cho dev/test.
    Simulator,
}

/// Khóa định danh người chơi: dùng cho dedup điểm, leaderboard và first-answer policy.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ParticipantKey {
    pub platform: Platform,
    pub user_id: UserId,
}

/// Tên hiển thị untrusted (có thể rỗng, chứa HTML); phải escape khi render và sanitize trước khi đọc.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct DisplayName(String);

impl DisplayName {
    pub fn new(value: impl Into<String>) -> Result<Self, ValidationError> {
        let value = value.into();
        check_text_length("display_name", &value, 0, MAX_DISPLAY_NAME_CHARS)?;
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for DisplayName {
    type Error = ValidationError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl From<DisplayName> for String {
    fn from(name: DisplayName) -> Self {
        name.0
    }
}

/// URL avatar: chỉ `https://`, tối đa 2048 ký tự.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct AvatarUrl(String);

impl AvatarUrl {
    pub fn new(value: impl Into<String>) -> Result<Self, ValidationError> {
        let value = value.into();
        check_text_length("avatar_url", &value, 1, MAX_URL_CHARS)?;
        let host_and_path = value.strip_prefix("https://").unwrap_or_default();
        if host_and_path.is_empty() || host_and_path.chars().any(char::is_whitespace) {
            return Err(ValidationError::InvalidFormat {
                field: "avatar_url",
            });
        }
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for AvatarUrl {
    type Error = ValidationError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl From<AvatarUrl> for String {
    fn from(url: AvatarUrl) -> Self {
        url.0
    }
}

/// Người chơi như contract `participant`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Participant {
    platform: Platform,
    platform_user_id: UserId,
    display_name: DisplayName,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    avatar_url: Option<AvatarUrl>,
}

impl Participant {
    pub fn new(
        key: ParticipantKey,
        display_name: DisplayName,
        avatar_url: Option<AvatarUrl>,
    ) -> Self {
        Self {
            platform: key.platform,
            platform_user_id: key.user_id,
            display_name,
            avatar_url,
        }
    }

    pub fn key(&self) -> ParticipantKey {
        ParticipantKey {
            platform: self.platform,
            user_id: self.platform_user_id.clone(),
        }
    }

    pub fn display_name(&self) -> &DisplayName {
        &self.display_name
    }

    pub fn avatar_url(&self) -> Option<&AvatarUrl> {
        self.avatar_url.as_ref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identity_ignores_display_name() -> Result<(), ValidationError> {
        let key = ParticipantKey {
            platform: Platform::Youtube,
            user_id: UserId::new("UC-user-kyn")?,
        };
        let first = Participant::new(key.clone(), DisplayName::new("Kyn")?, None);
        let renamed = Participant::new(key.clone(), DisplayName::new("Kyn mới")?, None);
        assert_eq!(first.key(), renamed.key());
        Ok(())
    }

    #[test]
    fn same_user_id_on_different_platforms_is_a_different_participant()
    -> Result<(), ValidationError> {
        let youtube = ParticipantKey {
            platform: Platform::Youtube,
            user_id: UserId::new("u-1")?,
        };
        let tiktok = ParticipantKey {
            platform: Platform::Tiktok,
            user_id: UserId::new("u-1")?,
        };
        assert_ne!(youtube, tiktok);
        Ok(())
    }

    #[test]
    fn rejects_non_https_avatar() {
        assert!(AvatarUrl::new("http://example.com/a.png").is_err());
        assert!(AvatarUrl::new("javascript:alert(1)").is_err());
        assert!(AvatarUrl::new("https://").is_err());
        assert!(AvatarUrl::new("https://example.com/a.png").is_ok());
    }

    #[test]
    fn allows_empty_but_bounded_display_name() {
        assert!(DisplayName::new("").is_ok());
        assert!(DisplayName::new("x".repeat(MAX_DISPLAY_NAME_CHARS + 1)).is_err());
    }
}
