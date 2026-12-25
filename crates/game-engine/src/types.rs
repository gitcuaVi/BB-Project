use live_quiz_domain::{SessionId, ValidationError};
use serde::{Deserialize, Serialize};

macro_rules! opaque_id {
    ($name:ident) => {
        #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(try_from = "String", into = "String")]
        pub struct $name(SessionId);
        impl $name {
            pub fn new(value: impl Into<String>) -> Result<Self, ValidationError> {
                Ok(Self(SessionId::new(value)?))
            }
            pub fn as_str(&self) -> &str {
                self.0.as_str()
            }
        }
        impl TryFrom<String> for $name {
            type Error = ValidationError;
            fn try_from(value: String) -> Result<Self, Self::Error> {
                Self::new(value)
            }
        }
        impl From<$name> for String {
            fn from(value: $name) -> Self {
                value.0.as_str().to_owned()
            }
        }
    };
}
opaque_id!(CommandId);
opaque_id!(GamePackId);
opaque_id!(PackageId);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct PackVersion(String);
impl PackVersion {
    pub fn new(value: impl Into<String>) -> Result<Self, ValidationError> {
        let value = value.into();
        let components: Vec<&str> = value.split('.').collect();
        if components.len() != 3
            || components.iter().any(|part| {
                part.is_empty()
                    || part.len() > 9
                    || !part.bytes().all(|byte| byte.is_ascii_digit())
                    || (part.len() > 1 && part.starts_with('0'))
            })
        {
            return Err(ValidationError::InvalidFormat {
                field: "game_pack_version",
            });
        }
        Ok(Self(value))
    }
    pub fn as_str(&self) -> &str {
        &self.0
    }
}
impl TryFrom<String> for PackVersion {
    type Error = ValidationError;
    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}
impl From<PackVersion> for String {
    fn from(value: PackVersion) -> Self {
        value.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionState {
    Active,
    Paused,
    Completed,
    Aborted,
}
impl SessionState {
    pub fn is_terminal(self) -> bool {
        matches!(self, Self::Completed | Self::Aborted)
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Paused => "paused",
            Self::Completed => "completed",
            Self::Aborted => "aborted",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AbortReason {
    OperatorRequested,
    RecoveryTerminated,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u64", into = "u64")]
pub struct SessionTime(u64);
impl SessionTime {
    pub fn from_unix_millis(value: u64) -> Result<Self, ValidationError> {
        if value > 253_402_300_799_999 {
            return Err(ValidationError::OutOfRange {
                field: "session_unix_millis",
                min: 0,
                max: 253_402_300_799_999,
                actual: i128::from(value),
            });
        }
        Ok(Self(value))
    }
    pub fn unix_millis(self) -> u64 {
        self.0
    }
}
impl TryFrom<u64> for SessionTime {
    type Error = ValidationError;
    fn try_from(value: u64) -> Result<Self, Self::Error> {
        Self::from_unix_millis(value)
    }
}
impl From<SessionTime> for u64 {
    fn from(value: SessionTime) -> Self {
        value.0
    }
}

/// Bằng giới hạn của `content-package-manifest`, để bộ câu hỏi nào cài được cũng chọn chơi được.
pub const MAX_PACK_TITLE_CHARS: usize = 200;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "PinnedGamePackRecord")]
pub struct PinnedGamePack {
    package_id: PackageId,
    game_pack_id: GamePackId,
    game_pack_version: PackVersion,
    title: String,
    total_questions_count: u16,
}
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PinnedGamePackRecord {
    pub package_id: PackageId,
    pub game_pack_id: GamePackId,
    pub game_pack_version: PackVersion,
    pub title: String,
    pub total_questions_count: u16,
}
impl TryFrom<PinnedGamePackRecord> for PinnedGamePack {
    type Error = ValidationError;
    fn try_from(value: PinnedGamePackRecord) -> Result<Self, Self::Error> {
        if !(1..=MAX_PACK_TITLE_CHARS).contains(&value.title.chars().count()) {
            return Err(ValidationError::InvalidFormat { field: "title" });
        }
        if !(1..=500).contains(&value.total_questions_count) {
            return Err(ValidationError::InvalidFormat {
                field: "total_questions_count",
            });
        }
        Ok(Self {
            package_id: value.package_id,
            game_pack_id: value.game_pack_id,
            game_pack_version: value.game_pack_version,
            title: value.title,
            total_questions_count: value.total_questions_count,
        })
    }
}
impl PinnedGamePack {
    pub fn package_id(&self) -> &PackageId {
        &self.package_id
    }
    pub fn game_pack_id(&self) -> &GamePackId {
        &self.game_pack_id
    }
    pub fn version(&self) -> &PackVersion {
        &self.game_pack_version
    }
    pub fn title(&self) -> &str {
        &self.title
    }
    pub fn total_questions_count(&self) -> u16 {
        self.total_questions_count
    }
}
