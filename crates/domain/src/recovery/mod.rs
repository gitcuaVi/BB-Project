//! Pure recovery of settled results. Runtime state/timers remain owned by the Engine (03.05).

mod sequence;
mod session;

pub use sequence::EventSequence;
pub use session::SettledSession;

use crate::SessionId;
use crate::ids::ClockEpochId;
use serde::{Deserialize, Serialize};

pub const RECOVERY_SCHEMA_VERSION: u32 = 1;

/// Internal storage envelope. SQL metadata must match this checksum-covered envelope.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecoverySnapshot {
    pub schema_version: u32,
    pub snapshot_version: EventSequence,
    pub clock_epoch_id: ClockEpochId,
    pub state: SettledSession,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapshotRejectionReason {
    ChecksumMismatch,
    UnsupportedVersion,
    InvalidPayload,
    MetadataMismatch,
    BeyondJournal,
    PayloadTooLarge,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RejectedSnapshot {
    pub version: EventSequence,
    pub reason: SnapshotRejectionReason,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryReport {
    pub state: SettledSession,
    pub snapshot: Option<RecoverySnapshot>,
    pub rejected_snapshots: Vec<RejectedSnapshot>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckpointWrite {
    Stored(EventSequence),
    AlreadyStored(EventSequence),
}

pub trait SessionRecoveryRepository {
    type Error: std::error::Error;

    /// Reads one consistent database view; never mutates runtime or stored projections.
    fn recover_session(&mut self, session_id: &SessionId) -> Result<RecoveryReport, Self::Error>;

    /// Derives a checkpoint from durable events. Exact repeated head/epoch is a no-op.
    fn checkpoint_session(
        &mut self,
        session_id: &SessionId,
        clock_epoch_id: &ClockEpochId,
    ) -> Result<CheckpointWrite, Self::Error>;
}
