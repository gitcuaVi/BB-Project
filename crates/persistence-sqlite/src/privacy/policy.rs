use crate::{LocalDatabase, PersistenceError};
use live_quiz_domain::ValidationError;
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};

/// Raw storage remains disabled; a nonzero window does not enable a raw-comment writer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "PolicyRecord")]
pub struct RetentionPolicy {
    raw_comment_retention_hours: u32,
    completed_session_retention_hours: u32,
}

impl RetentionPolicy {
    pub fn new(
        raw_comment_hours: u32,
        completed_session_hours: u32,
    ) -> Result<Self, ValidationError> {
        bounded(
            "raw_comment_retention_hours",
            u64::from(raw_comment_hours),
            0,
            8760,
        )?;
        bounded(
            "completed_session_retention_hours",
            u64::from(completed_session_hours),
            0,
            87600,
        )?;
        Ok(Self {
            raw_comment_retention_hours: raw_comment_hours,
            completed_session_retention_hours: completed_session_hours,
        })
    }
    /// Column defaults from migrations 0001 and 0003.
    pub(crate) fn default_policy() -> Self {
        Self {
            raw_comment_retention_hours: crate::settings::DEFAULT_RAW_COMMENT_RETENTION_HOURS,
            completed_session_retention_hours:
                crate::settings::DEFAULT_COMPLETED_SESSION_RETENTION_HOURS,
        }
    }
    pub fn raw_comment_retention_hours(self) -> u32 {
        self.raw_comment_retention_hours
    }
    pub fn completed_session_retention_hours(self) -> u32 {
        self.completed_session_retention_hours
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PolicyRecord {
    raw_comment_retention_hours: u32,
    completed_session_retention_hours: u32,
}

impl TryFrom<PolicyRecord> for RetentionPolicy {
    type Error = ValidationError;
    fn try_from(value: PolicyRecord) -> Result<Self, Self::Error> {
        Self::new(
            value.raw_comment_retention_hours,
            value.completed_session_retention_hours,
        )
    }
}

/// UTC wall-clock seconds for maintenance, supplied by the application; never a game deadline.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RetentionTime(u64);

impl RetentionTime {
    pub fn from_unix_seconds(value: u64) -> Result<Self, ValidationError> {
        bounded("retention_unix_seconds", value, 0, 253_402_300_799)?;
        Ok(Self(value))
    }
    pub fn unix_seconds(self) -> u64 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RetentionBatchSize(u32);

impl RetentionBatchSize {
    pub fn new(value: u32) -> Result<Self, ValidationError> {
        bounded("retention_batch_size", u64::from(value), 1, 100)?;
        Ok(Self(value))
    }
    pub fn get(self) -> u32 {
        self.0
    }
}

fn bounded(field: &'static str, value: u64, min: u64, max: u64) -> Result<(), ValidationError> {
    if value < min || value > max {
        return Err(ValidationError::OutOfRange {
            field,
            min,
            max,
            actual: i128::from(value),
        });
    }
    Ok(())
}

pub(super) fn read_policy(connection: &Connection) -> Result<RetentionPolicy, PersistenceError> {
    let (raw, completed): (u32,u32) = connection.query_row(
        "SELECT raw_comment_retention_hours,completed_session_retention_hours FROM app_settings WHERE singleton=1",
        [], |row| Ok((row.get(0)?,row.get(1)?)),
    ).map_err(|source| PersistenceError::sql("read retention policy", source))?;
    RetentionPolicy::new(raw, completed)
        .map_err(|source| PersistenceError::PrivacyValidation { source })
}

impl LocalDatabase {
    pub fn retention_policy(&self) -> Result<RetentionPolicy, PersistenceError> {
        read_policy(&self.connection)
    }

    /// Idempotent replacement of validated settings; does not enable raw-comment storage.
    pub fn set_retention_policy(
        &mut self,
        policy: RetentionPolicy,
    ) -> Result<(), PersistenceError> {
        let changed = self.connection.execute(
            "UPDATE app_settings SET raw_comment_retention_hours=?1,completed_session_retention_hours=?2 WHERE singleton=1",
            params![policy.raw_comment_retention_hours, policy.completed_session_retention_hours],
        ).map_err(|source| PersistenceError::sql("save retention policy", source))?;
        if changed != 1 {
            return Err(PersistenceError::RecoveryIntegrity {
                operation: "missing settings singleton",
            });
        }
        Ok(())
    }
}
