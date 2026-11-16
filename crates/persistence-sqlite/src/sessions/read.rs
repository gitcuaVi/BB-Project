use crate::{PersistenceError, event_log::MAX_JSON_BYTES, snapshots::checksum};
use live_quiz_domain::SessionId;
use live_quiz_game_engine::{SessionEvent, SessionSnapshot, SessionTime};
use rusqlite::{Connection, OptionalExtension, params};

pub(super) fn timestamp(
    connection: &Connection,
    time: SessionTime,
) -> Result<String, PersistenceError> {
    connection
        .query_row(
            "SELECT strftime('%Y-%m-%dT%H:%M:%fZ',?1/1000.0,'unixepoch')",
            [time.unix_millis() as i64],
            |row| row.get(0),
        )
        .map_err(|source| PersistenceError::sql("format session audit UTC", source))
}

pub(super) fn decode_event(
    payload: Option<String>,
    digest: String,
) -> Result<SessionEvent, PersistenceError> {
    let payload = payload.ok_or(PersistenceError::PayloadTooLarge)?;
    if checksum(&payload) != digest {
        return Err(PersistenceError::RecoveryIntegrity {
            operation: "session audit checksum",
        });
    }
    serde_json::from_str(&payload).map_err(|source| PersistenceError::Serialization {
        operation: "decode session event",
        source,
    })
}

pub(crate) fn load_session(
    connection: &Connection,
    id: &SessionId,
) -> Result<Option<SessionSnapshot>, PersistenceError> {
    let mut statement = connection
        .prepare(
            "SELECT session_revision,command_id,event_type,schema_version,
             CASE WHEN length(CAST(event_json AS BLOB))<=?2 THEN event_json END,checksum_sha256
         FROM session_audit WHERE session_id=?1 ORDER BY session_revision",
        )
        .map_err(|source| PersistenceError::sql("prepare session audit replay", source))?;
    let mut rows = statement
        .query(params![id.as_str(), MAX_JSON_BYTES as i64])
        .map_err(|source| PersistenceError::sql("load session audit", source))?;
    let mut previous: Option<SessionSnapshot> = None;
    while let Some(row) = rows
        .next()
        .map_err(|source| PersistenceError::sql("read session audit", source))?
    {
        let decoded = || -> rusqlite::Result<(i64, String, String, i64, Option<String>, String)> {
            Ok((
                row.get(0)?,
                row.get(1)?,
                row.get(2)?,
                row.get(3)?,
                row.get(4)?,
                row.get(5)?,
            ))
        };
        let (revision, command_id, event_type, version, payload, digest) = decoded()
            .map_err(|source| PersistenceError::sql("decode session audit row", source))?;
        let event = decode_event(payload, digest)?;
        if version != 1
            || event.snapshot().session_id() != id
            || event.snapshot().revision().get() != revision as u64
            || event.command().command_id().as_str() != command_id
            || event.kind().as_str() != event_type
        {
            return Err(PersistenceError::RecoveryIntegrity {
                operation: "session audit metadata mismatch",
            });
        }
        event
            .validate_after(previous.as_ref())
            .map_err(|source| PersistenceError::SessionLifecycle { source })?;
        previous = Some(event.snapshot().clone());
    }
    if let Some(snapshot) = &previous {
        validate_projection(connection, snapshot)?;
        validate_final(connection, snapshot)?;
        if snapshot.state().is_terminal() {
            crate::rounds::read::validate_session_checkpoint(connection, snapshot)?;
        }
    }
    Ok(previous)
}

fn validate_projection(
    connection: &Connection,
    snapshot: &SessionSnapshot,
) -> Result<(), PersistenceError> {
    let started = timestamp(connection, snapshot.started_at())?;
    let ended = snapshot
        .ended_at()
        .map(|time| timestamp(connection, time))
        .transpose()?;
    let matches:bool=connection.query_row(
        "SELECT EXISTS(SELECT 1 FROM live_sessions WHERE session_id=?1 AND package_id=?2 AND session_state=?3 AND started_at=?4 AND ended_at IS ?5)",
        params![snapshot.session_id().as_str(),snapshot.game_pack().package_id().as_str(),snapshot.state().as_str(),started,ended],|row|row.get(0),
    ).map_err(|source|PersistenceError::sql("verify session metadata projection",source))?;
    if !matches {
        return Err(PersistenceError::RecoveryIntegrity {
            operation: "session metadata differs from audit",
        });
    }
    Ok(())
}

fn validate_final(
    connection: &Connection,
    snapshot: &SessionSnapshot,
) -> Result<(), PersistenceError> {
    let stored:Option<(i64,i64,Option<String>,String)>=connection.query_row(
        "SELECT session_revision,schema_version,CASE WHEN length(CAST(snapshot_json AS BLOB))<=?2 THEN snapshot_json END,checksum_sha256
         FROM session_final_snapshots WHERE session_id=?1",params![snapshot.session_id().as_str(),MAX_JSON_BYTES as i64],
        |row|Ok((row.get(0)?,row.get(1)?,row.get(2)?,row.get(3)?)),
    ).optional().map_err(|source|PersistenceError::sql("load final session snapshot",source))?;
    match (snapshot.state().is_terminal(), stored) {
        (false, None) => Ok(()),
        (true, Some((revision, 1, payload, digest))) => {
            let payload = payload.ok_or(PersistenceError::PayloadTooLarge)?;
            if checksum(&payload) != digest {
                return Err(PersistenceError::RecoveryIntegrity {
                    operation: "final session snapshot checksum",
                });
            }
            let final_snapshot: SessionSnapshot =
                serde_json::from_str(&payload).map_err(|source| {
                    PersistenceError::Serialization {
                        operation: "decode final session snapshot",
                        source,
                    }
                })?;
            if &final_snapshot != snapshot || revision as u64 != snapshot.revision().get() {
                return Err(PersistenceError::SessionConflict);
            }
            Ok(())
        }
        _ => Err(PersistenceError::RecoveryIntegrity {
            operation: "missing or unexpected final session snapshot",
        }),
    }
}
