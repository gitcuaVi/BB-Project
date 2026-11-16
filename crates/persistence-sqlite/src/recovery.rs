use crate::event_log::{SETTLEMENT_EVENT, journal_head, replay_tail};
use crate::snapshots::{insert_snapshot, load_snapshot};
use crate::{LocalDatabase, PersistenceError};
use live_quiz_domain::ids::ClockEpochId;
use live_quiz_domain::recovery::{
    CheckpointWrite, EventSequence, RECOVERY_SCHEMA_VERSION, RecoveryReport, RecoverySnapshot,
    SessionRecoveryRepository,
};
use live_quiz_domain::{RoundId, RoundResult, SessionId};
use rusqlite::{Connection, TransactionBehavior, params};

impl SessionRecoveryRepository for LocalDatabase {
    type Error = PersistenceError;

    fn recover_session(&mut self, session_id: &SessionId) -> Result<RecoveryReport, Self::Error> {
        let transaction = self
            .connection
            .transaction()
            .map_err(|source| PersistenceError::sql("begin recovery read", source))?;
        let report = recover(&transaction, session_id)?;
        transaction
            .commit()
            .map_err(|source| PersistenceError::sql("finish recovery read", source))?;
        Ok(report)
    }

    fn checkpoint_session(
        &mut self,
        session_id: &SessionId,
        clock_epoch_id: &ClockEpochId,
    ) -> Result<CheckpointWrite, Self::Error> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|source| PersistenceError::sql("begin recovery checkpoint", source))?;
        let report = recover(&transaction, session_id)?;
        if report.rejected_snapshots.is_empty() {
            if let Some(snapshot) = &report.snapshot {
                if snapshot.state == report.state && &snapshot.clock_epoch_id == clock_epoch_id {
                    return Ok(CheckpointWrite::AlreadyStored(snapshot.snapshot_version));
                }
            }
        }
        let version: i64 = transaction
            .query_row(
                "SELECT COALESCE(MAX(snapshot_version),0) FROM snapshots WHERE session_id=?1",
                [session_id.as_str()],
                |row| row.get(0),
            )
            .map_err(|source| PersistenceError::sql("read snapshot version", source))?;
        let version = EventSequence::new(version as u64)
            .and_then(EventSequence::next)
            .map_err(|source| PersistenceError::Replay { source })?;
        let snapshot = RecoverySnapshot {
            schema_version: RECOVERY_SCHEMA_VERSION,
            snapshot_version: version,
            clock_epoch_id: clock_epoch_id.clone(),
            state: report.state,
        };
        insert_snapshot(&transaction, &snapshot)?;
        #[cfg(test)]
        if std::env::var("LQS_SNAPSHOT_CRASH").as_deref() == Ok("before_commit") {
            std::process::exit(72);
        }
        transaction
            .commit()
            .map_err(|source| PersistenceError::sql("commit recovery checkpoint", source))?;
        Ok(CheckpointWrite::Stored(version))
    }
}

pub(crate) fn recover(
    connection: &Connection,
    session_id: &SessionId,
) -> Result<RecoveryReport, PersistenceError> {
    let exists: bool = connection
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM live_sessions WHERE session_id=?1)",
            [session_id.as_str()],
            |row| row.get(0),
        )
        .map_err(|source| PersistenceError::sql("find recovery session", source))?;
    if !exists {
        return Err(PersistenceError::SessionNotFound);
    }
    let head = journal_head(connection, session_id)?;
    let unsupported: bool = connection.query_row(
        "SELECT EXISTS(SELECT 1 FROM event_log WHERE session_id=?1 AND (event_type<>?2 OR schema_version<>1))",
        params![session_id.as_str(), SETTLEMENT_EVENT], |row| row.get(0),
    ).map_err(|source| PersistenceError::sql("validate journal versions", source))?;
    if unsupported {
        return Err(PersistenceError::RecoveryIntegrity {
            operation: "unsupported journal event or version",
        });
    }
    let mut report = load_snapshot(connection, session_id, head)?;
    replay_tail(connection, &mut report.state)?;
    if report.state.last_event_sequence() != head {
        return Err(PersistenceError::RecoveryIntegrity {
            operation: "replay did not reach journal head",
        });
    }
    validate_results(connection, &report)?;
    Ok(report)
}

fn validate_results(
    connection: &Connection,
    report: &RecoveryReport,
) -> Result<(), PersistenceError> {
    let mut statement = connection
        .prepare(
            "SELECT round_id,result_json FROM round_results WHERE session_id=?1 ORDER BY round_id",
        )
        .map_err(|source| PersistenceError::sql("prepare recovered result verification", source))?;
    let results = statement
        .query_map([report.state.session_id().as_str()], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })
        .map_err(|source| PersistenceError::sql("read recovered result verification", source))?;
    let mut count = 0;
    for result in results {
        let (round_id, payload) = result
            .map_err(|source| PersistenceError::sql("decode recovered result row", source))?;
        let round_id =
            RoundId::new(round_id).map_err(|source| PersistenceError::Replay { source })?;
        let result: RoundResult =
            serde_json::from_str(&payload).map_err(|source| PersistenceError::Serialization {
                operation: "verify recovered result",
                source,
            })?;
        if report.state.results().get(&round_id) != Some(&result) {
            return Err(PersistenceError::RecoveryIntegrity {
                operation: "journal and result projection disagree",
            });
        }
        count += 1;
    }
    if count != report.state.results().len() {
        return Err(PersistenceError::RecoveryIntegrity {
            operation: "journal and result count disagree",
        });
    }
    Ok(())
}
