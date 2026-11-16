//! ID opaque theo contract `opaque_id`: 1–256 code point, không suy luận cấu trúc.

use crate::error::{ValidationError, check_text_length};
use serde::{Deserialize, Serialize};
use std::fmt;

pub const MAX_ID_CHARS: usize = 256;

macro_rules! opaque_id {
    ($(#[$meta:meta])* $name:ident, $field:literal) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(try_from = "String", into = "String")]
        pub struct $name(String);

        impl $name {
            pub fn new(value: impl Into<String>) -> Result<Self, ValidationError> {
                let value = value.into();
                check_text_length($field, &value, 1, MAX_ID_CHARS)?;
                Ok(Self(value))
            }

            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl TryFrom<String> for $name {
            type Error = ValidationError;

            fn try_from(value: String) -> Result<Self, Self::Error> {
                Self::new(value)
            }
        }

        impl From<$name> for String {
            fn from(id: $name) -> Self {
                id.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str(&self.0)
            }
        }
    };
}

opaque_id!(SessionId, "session_id");
opaque_id!(RoundId, "round_id");
opaque_id!(QuestionId, "question_id");
opaque_id!(
    /// `platform_user_id`: định danh người chơi trên một nền tảng. Không bao giờ là display name.
    UserId,
    "platform_user_id"
);
opaque_id!(
    /// `event_id` do connector cấp; `(platform, event_id)` là khóa dedup.
    EventId,
    "event_id"
);
opaque_id!(AssetId, "image_asset_id");
opaque_id!(ClockEpochId, "clock_epoch_id");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_empty_id() {
        assert_eq!(
            SessionId::new(""),
            Err(ValidationError::Empty {
                field: "session_id"
            })
        );
    }

    #[test]
    fn rejects_id_longer_than_256_code_points() {
        let too_long = "đ".repeat(MAX_ID_CHARS + 1);
        assert_eq!(
            UserId::new(too_long),
            Err(ValidationError::TooLong {
                field: "platform_user_id",
                max_chars: MAX_ID_CHARS
            })
        );
    }

    #[test]
    fn accepts_256_multibyte_code_points() {
        assert!(RoundId::new("đ".repeat(MAX_ID_CHARS)).is_ok());
    }

    #[test]
    fn keeps_id_opaque_without_trimming() {
        let id = EventId::new(" evt 1 ").map(|id| id.as_str().to_owned());
        assert_eq!(id, Ok(" evt 1 ".to_owned()));
    }
}
