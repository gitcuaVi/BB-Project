mod replay;
mod snapshots;
use crate::{LocalDatabase, PersistenceError, event_log::MAX_JSON_BYTES, snapshots::checksum};
use live_quiz_domain::SessionId;
use live_quiz_game_engine::recovery::*;
use rusqlite::{Connection, Transaction, TransactionBehavior, params};

fn integrity(operation: &'static str) -> PersistenceError {
    PersistenceError::RecoveryIntegrity { operation }
}

impl RuntimeRecoveryStore for LocalDatabase {
    fn recover_open_runtime(&mut self) -> Result<Option<RuntimeRecoveryReport>, Self::Error> {
        let transaction = self
            .connection
            .transaction()
            .map_err(|source| PersistenceError::sql("begin runtime recovery", source))?;
        let mut statement = transaction.prepare("SELECT session_id FROM live_sessions WHERE session_state IN ('active','paused') ORDER BY session_id LIMIT 2")
            .map_err(|source| PersistenceError::sql("prepare runtime candidates", source))?;
        let ids = statement
            .query_map([], |row| row.get::<_, String>(0))
            .map_err(|source| PersistenceError::sql("query runtime candidates", source))?
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(|source| PersistenceError::sql("read runtime candidates", source))?;
        drop(statement);
        if ids.len() > 1 {
            return Err(PersistenceError::SessionInUse);
        }
        let report = ids
            .first()
            .map(|id| {
                let id = SessionId::new(id)
                    .map_err(|source| PersistenceError::PrivacyValidation { source })?;
                recover(&transaction, &id)
            })
            .transpose()?;
        transaction
            .commit()
            .map_err(|source| PersistenceError::sql("finish runtime recovery", source))?;
        Ok(report)
    }
    fn checkpoint_runtime(&mut self, snapshot: &RuntimeSnapshot) -> Result<(), Self::Error> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|source| PersistenceError::sql("begin runtime checkpoint", source))?;
        let canonical = current(&transaction, snapshot.session.session_id())?;
        snapshot
            .validate_against(&canonical)
            .map_err(|source| PersistenceError::RoundLifecycle { source })?;
        snapshots::save(&transaction, snapshot)?;
        transaction
            .commit()
            .map_err(|source| PersistenceError::sql("commit runtime checkpoint", source))
    }
}
fn current(connection: &Connection, id: &SessionId) -> Result<RuntimeSnapshot, PersistenceError> {
    let session = crate::sessions::load_lifecycle(connection, id)?
        .ok_or_else(|| integrity("missing lifecycle runtime"))?;
    let round = crate::rounds::read::load(connection, id)?;
    let session = if let Some(round) = &round {
        session
            .with_round_checkpoint(round)
            .map_err(|source| PersistenceError::RoundLifecycle { source })?
    } else {
        session
    };
    let state = RuntimeSnapshot {
        schema_version: 1,
        session,
        round,
    };
    state
        .validate()
        .map_err(|source| PersistenceError::RoundLifecycle { source })?;
    Ok(state)
}
pub(crate) fn capture(
    transaction: &Transaction<'_>,
    id: &SessionId,
) -> Result<(), PersistenceError> {
    let state = current(transaction, id)?;
    snapshots::save(transaction, &state)
}
fn recover(
    connection: &Connection,
    id: &SessionId,
) -> Result<RuntimeRecoveryReport, PersistenceError> {
    // Check authoritative journals/projections even when a recent checkpoint has a valid checksum.
    let canonical = current(connection, id)?;
    let mut rejected_snapshots = Vec::new();
    let mut statement = connection.prepare("SELECT snapshot_number,session_revision,round_sequence,schema_version,CASE WHEN length(CAST(snapshot_json AS BLOB))<=?2 THEN snapshot_json END,checksum_sha256 FROM runtime_snapshots WHERE session_id=?1 ORDER BY snapshot_number DESC")
        .map_err(|source| PersistenceError::sql("prepare runtime snapshots", source))?;
    let mut rows = statement
        .query(params![id.as_str(), MAX_JSON_BYTES as i64])
        .map_err(|source| PersistenceError::sql("query runtime snapshots", source))?;
    while let Some(row) = rows
        .next()
        .map_err(|source| PersistenceError::sql("read runtime snapshot", source))?
    {
        let stored = snapshots::Stored::read(row)
            .map_err(|source| PersistenceError::sql("decode runtime snapshot row", source))?;
        let selected = match stored.verify(id) {
            Ok(snapshot) => {
                let limit = (
                    snapshot.session.revision().get(),
                    snapshot.session.round_sequence().get(),
                );
                match replay::replay(connection, id, None, Some(limit)) {
                    Ok((prefix, _)) if snapshot.validate_against(&prefix).is_ok() => Ok(snapshot),
                    Err(error @ PersistenceError::Sqlite { .. }) => return Err(error),
                    _ => Err(RuntimeSnapshotRejection::JournalMismatch),
                }
            }
            Err(reason) => Err(reason),
        };
        match selected {
            Ok(snapshot) => {
                let (state, replayed_transitions) =
                    replay::replay(connection, id, Some(snapshot), None)?;
                state
                    .validate_against(&canonical)
                    .map_err(|source| PersistenceError::RoundLifecycle { source })?;
                return Ok(RuntimeRecoveryReport {
                    state,
                    selected_snapshot: Some(stored.number as u64),
                    rejected_snapshots,
                    replayed_transitions,
                });
            }
            Err(reason) => rejected_snapshots.push(RejectedRuntimeSnapshot {
                number: stored.number as u64,
                reason,
            }),
        }
    }
    let (state, replayed_transitions) = replay::replay(connection, id, None, None)?;
    state
        .validate_against(&canonical)
        .map_err(|source| PersistenceError::RoundLifecycle { source })?;
    Ok(RuntimeRecoveryReport {
        state,
        selected_snapshot: None,
        rejected_snapshots,
        replayed_transitions,
    })
}
