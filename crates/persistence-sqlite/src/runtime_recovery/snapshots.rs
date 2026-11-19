use super::*;

pub(super) struct Stored {
    pub number: i64,
    revision: i64,
    sequence: i64,
    version: i64,
    payload: Option<String>,
    digest: String,
}
impl Stored {
    pub fn read(row: &rusqlite::Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            number: row.get(0)?,
            revision: row.get(1)?,
            sequence: row.get(2)?,
            version: row.get(3)?,
            payload: row.get(4)?,
            digest: row.get(5)?,
        })
    }
    pub fn verify(&self, id: &SessionId) -> Result<RuntimeSnapshot, RuntimeSnapshotRejection> {
        use RuntimeSnapshotRejection as R;
        if self.version != 1 {
            return Err(R::Version);
        }
        let payload = self.payload.as_deref().ok_or(R::Payload)?;
        if checksum(payload) != self.digest {
            return Err(R::Checksum);
        }
        let snapshot: RuntimeSnapshot = serde_json::from_str(payload).map_err(|_| R::Payload)?;
        snapshot.validate().map_err(|_| R::Payload)?;
        if snapshot.session.session_id() != id
            || snapshot.session.revision().get() != self.revision as u64
            || snapshot.session.round_sequence().get() != self.sequence as u64
        {
            return Err(R::Metadata);
        }
        Ok(snapshot)
    }
}
pub(super) fn save(
    transaction: &Transaction<'_>,
    snapshot: &RuntimeSnapshot,
) -> Result<(), PersistenceError> {
    snapshot
        .validate()
        .map_err(|source| PersistenceError::RoundLifecycle { source })?;
    let payload =
        serde_json::to_string(snapshot).map_err(|source| PersistenceError::Serialization {
            operation: "encode runtime checkpoint",
            source,
        })?;
    if payload.len() > MAX_JSON_BYTES {
        return Err(PersistenceError::PayloadTooLarge);
    }
    // Identical periodic polls do not grow storage. A later registry update at the same cursor does.
    let duplicate: bool = transaction.query_row("SELECT COALESCE((SELECT checksum_sha256=?2 FROM runtime_snapshots WHERE session_id=?1 ORDER BY snapshot_number DESC LIMIT 1),0)",params![snapshot.session.session_id().as_str(),checksum(&payload)],|row| row.get(0))
        .map_err(|source| PersistenceError::sql("lookup runtime checkpoint head", source))?;
    if duplicate {
        return Ok(());
    }
    transaction.execute("INSERT INTO runtime_snapshots(session_id,snapshot_number,session_revision,round_sequence,schema_version,snapshot_json,checksum_sha256) SELECT ?1,COALESCE(MAX(snapshot_number),0)+1,?2,?3,1,?4,?5 FROM runtime_snapshots WHERE session_id=?1",
        params![snapshot.session.session_id().as_str(),snapshot.session.revision().get() as i64,snapshot.session.round_sequence().get() as i64,payload,checksum(&payload)])
        .map_err(|source| PersistenceError::sql("append runtime checkpoint", source))?;
    fault();
    Ok(())
}
#[cfg(test)]
fn fault() {
    if std::env::var("LQS_RUNTIME_CRASH").as_deref() == Ok("snapshot") {
        std::process::exit(77);
    }
}
#[cfg(not(test))]
fn fault() {}
