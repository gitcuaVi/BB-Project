use crate::PersistenceError;
use live_quiz_domain::SessionId;
use live_quiz_domain::recovery::{EventSequence, SettledSession};
use live_quiz_domain::repository::RoundSettlement;
use rusqlite::{Connection, Transaction, params};

pub(crate) const SETTLEMENT_EVENT: &str = "round_result_committed";
pub(crate) const MAX_JSON_BYTES: usize = 16 * 1024 * 1024;

pub(crate) fn journal_head(
    connection: &Connection,
    session_id: &SessionId,
) -> Result<EventSequence, PersistenceError> {
    let (count, head): (i64, i64) = connection
        .query_row(
            "SELECT COUNT(*),COALESCE(MAX(sequence_number),0) FROM event_log WHERE session_id=?1",
            [session_id.as_str()],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .map_err(|source| PersistenceError::sql("read journal head", source))?;
    if count != head {
        return Err(PersistenceError::RecoveryIntegrity {
            operation: "journal sequence gap",
        });
    }
    EventSequence::new(head as u64).map_err(|source| PersistenceError::Replay { source })
}

/// INSERT-only writer. Its caller owns the result/leaderboard transaction; no public raw append.
pub(crate) fn append_settlement(
    transaction: &Transaction<'_>,
    settlement: &RoundSettlement,
    payload: &str,
) -> Result<(), PersistenceError> {
    if payload.len() > MAX_JSON_BYTES {
        return Err(PersistenceError::PayloadTooLarge);
    }
    let head = journal_head(transaction, settlement.session_id())?;
    // Called after inserting the new result: every earlier result must still have its receipt.
    let result_count: i64 = transaction
        .query_row(
            "SELECT COUNT(*) FROM round_results WHERE session_id=?1",
            [settlement.session_id().as_str()],
            |row| row.get(0),
        )
        .map_err(|source| PersistenceError::sql("verify result receipt coverage", source))?;
    if result_count as u64 != head.get() + 1 {
        return Err(PersistenceError::RecoveryIntegrity {
            operation: "result receipt coverage differs from journal head",
        });
    }
    let sequence = head
        .next()
        .map_err(|source| PersistenceError::Replay { source })?;
    transaction
        .execute(
            "INSERT INTO event_log
         (session_id,sequence_number,event_id,event_type,schema_version,occurred_at,payload_json)
         VALUES (?1,?2,?3,?4,1,strftime('%Y-%m-%dT%H:%M:%fZ','now'),?5)",
            params![
                settlement.session_id().as_str(),
                sequence.get() as i64,
                settlement.round_id().as_str(),
                SETTLEMENT_EVENT,
                payload
            ],
        )
        .map_err(|source| PersistenceError::sql("append settlement receipt", source))?;
    Ok(())
}

pub(crate) fn replay_tail(
    connection: &Connection,
    state: &mut SettledSession,
) -> Result<(), PersistenceError> {
    let mut statement = connection
        .prepare(
            "SELECT sequence_number,event_id,event_type,schema_version,
             CASE WHEN length(CAST(payload_json AS BLOB))<=?3 THEN payload_json END
         FROM event_log WHERE session_id=?1 AND sequence_number>?2 ORDER BY sequence_number",
        )
        .map_err(|source| PersistenceError::sql("prepare recovery tail", source))?;
    let mut rows = statement
        .query(params![
            state.session_id().as_str(),
            state.last_event_sequence().get() as i64,
            MAX_JSON_BYTES as i64
        ])
        .map_err(|source| PersistenceError::sql("read recovery tail", source))?;
    while let Some(row) = rows
        .next()
        .map_err(|source| PersistenceError::sql("read recovery event", source))?
    {
        let decode = || -> rusqlite::Result<(i64, String, String, i64, Option<String>)> {
            Ok((
                row.get(0)?,
                row.get(1)?,
                row.get(2)?,
                row.get(3)?,
                row.get(4)?,
            ))
        };
        let (sequence, event_id, event_type, version, payload) =
            decode().map_err(|source| PersistenceError::sql("decode recovery event", source))?;
        if event_type != SETTLEMENT_EVENT || version != 1 {
            return Err(PersistenceError::RecoveryIntegrity {
                operation: "unsupported journal event or version",
            });
        }
        let payload = payload.ok_or(PersistenceError::PayloadTooLarge)?;
        let settlement: RoundSettlement =
            serde_json::from_str(&payload).map_err(|source| PersistenceError::Serialization {
                operation: "decode settlement receipt",
                source,
            })?;
        if settlement.round_id().as_str() != event_id {
            return Err(PersistenceError::RecoveryIntegrity {
                operation: "event ID differs from settled round",
            });
        }
        let sequence = EventSequence::new(sequence as u64)
            .map_err(|source| PersistenceError::Replay { source })?;
        state
            .replay(sequence, &settlement)
            .map_err(|source| PersistenceError::Replay { source })?;
    }
    Ok(())
}
