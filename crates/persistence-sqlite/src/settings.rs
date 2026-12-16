//! Public Studio settings (08.04b). A closed set of typed fields: free-form keys cannot be stored,
//! so a secret has no place to go. Secrets live in the OS credential vault.

use crate::{LocalDatabase, PersistenceError, privacy::RetentionPolicy};
use live_quiz_domain::ValidationError;
use rusqlite::params;
use serde::{Deserialize, Serialize};

const MAX_AUDIO_VOLUME_PERCENT: u8 = 100;
// Must match the column defaults in migrations 0001 and 0003.
const DEFAULT_AUDIO_VOLUME_PERCENT: u8 = 100;
pub(crate) const DEFAULT_RAW_COMMENT_RETENTION_HOURS: u32 = 0;
pub(crate) const DEFAULT_COMPLETED_SESSION_RETENTION_HOURS: u32 = 720;

/// Serialized flat, the same shape it is read from, so an export can be read back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "SettingsRecord", into = "SettingsRecord")]
pub struct PublicSettings {
    audio_volume_percent: u8,
    retention: RetentionPolicy,
}

impl PublicSettings {
    pub fn new(
        audio_volume_percent: u8,
        raw_comment_retention_hours: u32,
        completed_session_retention_hours: u32,
    ) -> Result<Self, ValidationError> {
        if audio_volume_percent > MAX_AUDIO_VOLUME_PERCENT {
            return Err(ValidationError::OutOfRange {
                field: "audio_volume_percent",
                min: 0,
                max: u64::from(MAX_AUDIO_VOLUME_PERCENT),
                actual: i128::from(audio_volume_percent),
            });
        }
        Ok(Self {
            audio_volume_percent,
            retention: RetentionPolicy::new(
                raw_comment_retention_hours,
                completed_session_retention_hours,
            )?,
        })
    }

    /// The schema defaults.
    pub fn defaults() -> Self {
        Self {
            audio_volume_percent: DEFAULT_AUDIO_VOLUME_PERCENT,
            retention: RetentionPolicy::default_policy(),
        }
    }

    pub fn audio_volume_percent(self) -> u8 {
        self.audio_volume_percent
    }

    pub fn raw_comment_retention_hours(self) -> u32 {
        self.retention.raw_comment_retention_hours()
    }

    pub fn completed_session_retention_hours(self) -> u32 {
        self.retention.completed_session_retention_hours()
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SettingsRecord {
    audio_volume_percent: u8,
    raw_comment_retention_hours: u32,
    completed_session_retention_hours: u32,
}

impl From<PublicSettings> for SettingsRecord {
    fn from(settings: PublicSettings) -> Self {
        Self {
            audio_volume_percent: settings.audio_volume_percent,
            raw_comment_retention_hours: settings.raw_comment_retention_hours(),
            completed_session_retention_hours: settings.completed_session_retention_hours(),
        }
    }
}

impl TryFrom<SettingsRecord> for PublicSettings {
    type Error = ValidationError;

    fn try_from(value: SettingsRecord) -> Result<Self, Self::Error> {
        Self::new(
            value.audio_volume_percent,
            value.raw_comment_retention_hours,
            value.completed_session_retention_hours,
        )
    }
}

impl LocalDatabase {
    pub fn public_settings(&self) -> Result<PublicSettings, PersistenceError> {
        let (volume, raw, completed): (u8, u32, u32) = self
            .connection
            .query_row(
                "SELECT audio_volume_percent,raw_comment_retention_hours,
                        completed_session_retention_hours
                 FROM app_settings WHERE singleton=1",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .map_err(|source| PersistenceError::sql("read public settings", source))?;
        PublicSettings::new(volume, raw, completed)
            .map_err(|source| PersistenceError::PrivacyValidation { source })
    }

    /// Replaces all public settings in one statement; repeating the same value is harmless.
    pub fn save_public_settings(
        &mut self,
        settings: PublicSettings,
    ) -> Result<(), PersistenceError> {
        let changed = self
            .connection
            .execute(
                "UPDATE app_settings SET audio_volume_percent=?1,
                    raw_comment_retention_hours=?2, completed_session_retention_hours=?3
                 WHERE singleton=1",
                params![
                    settings.audio_volume_percent,
                    settings.raw_comment_retention_hours(),
                    settings.completed_session_retention_hours()
                ],
            )
            .map_err(|source| PersistenceError::sql("save public settings", source))?;
        if changed != 1 {
            return Err(PersistenceError::RecoveryIntegrity {
                operation: "missing settings singleton",
            });
        }
        Ok(())
    }

    /// Restores the schema defaults. Pack selection, sessions and credentials are untouched.
    pub fn reset_public_settings(&mut self) -> Result<PublicSettings, PersistenceError> {
        self.save_public_settings(PublicSettings::defaults())?;
        self.public_settings()
    }
}
