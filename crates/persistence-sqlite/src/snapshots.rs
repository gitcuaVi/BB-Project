use crate::PersistenceError;
use crate::event_log::MAX_JSON_BYTES;
use live_quiz_domain::SessionId;
use live_quiz_domain::recovery::{
    EventSequence, RECOVERY_SCHEMA_VERSION, RecoveryReport, RecoverySnapshot, RejectedSnapshot,
    SettledSession, SnapshotRejectionReason,
};
use rusqlite::{Connection, Row, Transaction, params};
use sha2::{Digest, Sha256};

struct StoredSnapshot {
    version: i64,
    cursor: i64,
    clock_epoch: String,
    schema_version: i64,
    payload: Option<String>,
    checksum: String,
}

impl StoredSnapshot {
    fn read(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            version: row.get(0)?,
            cursor: row.get(1)?,
            clock_epoch: row.get(2)?,
            schema_version: row.get(3)?,
            payload: row.get(4)?,
            checksum: row.get(5)?,
        })
    }

    fn verify(
        &self,
        session_id: &SessionId,
        head: EventSequence,
    ) -> Result<RecoverySnapshot, SnapshotRejectionReason> {
        use SnapshotRejectionReason as Rejection;
        if self.schema_version != i64::from(RECOVERY_SCHEMA_VERSION) {
            return Err(Rejection::UnsupportedVersion);
        }
        let payload = self.payload.as_deref().ok_or(Rejection::PayloadTooLarge)?;
        if checksum(payload) != self.checksum {
            return Err(Rejection::ChecksumMismatch);
        }
        let snapshot: RecoverySnapshot =
            serde_json::from_str(payload).map_err(|_| Rejection::InvalidPayload)?;
        if snapshot.schema_version != RECOVERY_SCHEMA_VERSION {
            return Err(Rejection::UnsupportedVersion);
        }
        if snapshot.snapshot_version.get() != self.version as u64
            || snapshot.state.session_id() != session_id
            || snapshot.state.last_event_sequence().get() != self.cursor as u64
            || snapshot.clock_epoch_id.as_str() != self.clock_epoch
        {
            return Err(Rejection::MetadataMismatch);
        }
        if snapshot.state.last_event_sequence() > head {
            return Err(Rejection::BeyondJournal);
        }
        Ok(snapshot)
    }
}

pub(crate) fn checksum(payload: &str) -> String {
    format!("{:x}", Sha256::digest(payload.as_bytes()))
}

pub(crate) fn load_snapshot(
    connection: &Connection,
    session_id: &SessionId,
    head: EventSequence,
) -> Result<RecoveryReport, PersistenceError> {
    let mut statement = connection.prepare(
        "SELECT snapshot_version,last_event_sequence,clock_epoch_id,schema_version,
             CASE WHEN length(CAST(snapshot_json AS BLOB))<=?2 THEN snapshot_json END,checksum_sha256
         FROM snapshots WHERE session_id=?1 ORDER BY snapshot_version DESC",
    ).map_err(|source| PersistenceError::sql("prepare recovery snapshots", source))?;
    let candidates = statement
        .query_map(
            params![session_id.as_str(), MAX_JSON_BYTES as i64],
            StoredSnapshot::read,
        )
        .map_err(|source| PersistenceError::sql("read recovery snapshots", source))?;
    let mut rejected_snapshots = Vec::new();
    for candidate in candidates {
        let candidate = candidate
            .map_err(|source| PersistenceError::sql("decode snapshot metadata", source))?;
        match candidate.verify(session_id, head) {
            Ok(snapshot) => {
                return Ok(RecoveryReport {
                    state: snapshot.state.clone(),
                    snapshot: Some(snapshot),
                    rejected_snapshots,
                });
            }
            Err(reason) => rejected_snapshots.push(RejectedSnapshot {
                version: EventSequence::new(candidate.version as u64)
                    .map_err(|source| PersistenceError::Replay { source })?,
                reason,
            }),
        }
    }
    Ok(RecoveryReport {
        state: SettledSession::new(session_id.clone()),
        snapshot: None,
        rejected_snapshots,
    })
}

pub(crate) fn insert_snapshot(
    transaction: &Transaction<'_>,
    snapshot: &RecoverySnapshot,
) -> Result<(), PersistenceError> {
    let payload =
        serde_json::to_string(snapshot).map_err(|source| PersistenceError::Serialization {
            operation: "encode recovery snapshot",
            source,
        })?;
    if payload.len() > MAX_JSON_BYTES {
        return Err(PersistenceError::PayloadTooLarge);
    }
    transaction.execute(
        "INSERT INTO snapshots
         (session_id,snapshot_version,last_event_sequence,clock_epoch_id,schema_version,snapshot_json,checksum_sha256)
         VALUES (?1,?2,?3,?4,?5,?6,?7)",
        params![snapshot.state.session_id().as_str(), snapshot.snapshot_version.get() as i64,
            snapshot.state.last_event_sequence().get() as i64, snapshot.clock_epoch_id.as_str(),
            snapshot.schema_version, payload, checksum(&payload)],
    ).map_err(|source| PersistenceError::sql("insert recovery snapshot", source))?;
    Ok(())
}
