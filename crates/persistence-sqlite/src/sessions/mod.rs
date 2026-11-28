mod pack;
pub(crate) use pack::load_pack;
mod read;
pub(crate) use read::load_session as load_lifecycle;

use crate::{LocalDatabase, PersistenceError, event_log::MAX_JSON_BYTES, snapshots::checksum};
use live_quiz_domain::SessionId;
use live_quiz_game_engine::{
    CommandId, GamePackId, PackVersion, PinnedGamePack, SessionCommand, SessionEvent,
    SessionOutcome, SessionSnapshot, SessionStore,
};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};

impl SessionStore for LocalDatabase {
    type Error = PersistenceError;
    fn load_round_checkpoint(
        &mut self,
        id: &SessionId,
    ) -> Result<Option<live_quiz_game_engine::rounds::RoundCheckpoint>, Self::Error> {
        let transaction = self
            .connection
            .transaction()
            .map_err(|source| PersistenceError::sql("begin round checkpoint load", source))?;
        let round = crate::rounds::read::load(&transaction, id)?;
        transaction
            .commit()
            .map_err(|source| PersistenceError::sql("finish round checkpoint load", source))?;
        Ok(round)
    }
    fn load_open_session(&mut self) -> Result<Option<SessionSnapshot>, Self::Error> {
        let transaction = self
            .connection
            .transaction()
            .map_err(|source| PersistenceError::sql("begin lifecycle load", source))?;
        let ids = {
            let mut statement=transaction.prepare("SELECT session_id FROM live_sessions WHERE session_state IN ('active','paused') ORDER BY session_id LIMIT 2")
            .map_err(|source|PersistenceError::sql("prepare unfinished sessions",source))?;
            statement
                .query_map([], |row| row.get::<_, String>(0))
                .map_err(|source| PersistenceError::sql("load unfinished sessions", source))?
                .collect::<rusqlite::Result<Vec<_>>>()
                .map_err(|source| PersistenceError::sql("read unfinished session IDs", source))?
        };
        if ids.len() > 1 {
            return Err(PersistenceError::SessionInUse);
        }
        let snapshot = if let Some(id) = ids.first() {
            let id = SessionId::new(id)
                .map_err(|source| PersistenceError::PrivacyValidation { source })?;
            let snapshot =
                read::load_session(&transaction, &id)?.ok_or(PersistenceError::SessionConflict)?;
            Some(crate::rounds::read::merge(&transaction, snapshot)?)
        } else {
            None
        };
        transaction
            .commit()
            .map_err(|source| PersistenceError::sql("finish lifecycle load", source))?;
        Ok(snapshot)
    }
    fn find_session_command(
        &mut self,
        id: &CommandId,
    ) -> Result<Option<SessionEvent>, Self::Error> {
        let transaction = self
            .connection
            .transaction()
            .map_err(|source| PersistenceError::sql("begin session command lookup", source))?;
        let result = find_command(&transaction, id)?;
        transaction
            .commit()
            .map_err(|source| PersistenceError::sql("finish session command lookup", source))?;
        Ok(result)
    }
    fn load_ready_game_pack(
        &mut self,
        id: &GamePackId,
        version: &PackVersion,
    ) -> Result<PinnedGamePack, Self::Error> {
        pack::load_pack(&self.connection, id, version)
    }
    fn commit_session_event(
        &mut self,
        event: &SessionEvent,
    ) -> Result<SessionOutcome, Self::Error> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|source| PersistenceError::sql("begin session lifecycle commit", source))?;
        if let Some(previous) = find_command(&transaction, event.command().command_id())? {
            return if previous.command() == event.command() {
                Ok(SessionOutcome {
                    event: previous,
                    was_replayed: true,
                })
            } else {
                Err(PersistenceError::SessionConflict)
            };
        }
        let snapshot = event.snapshot();
        let previous = read::load_session(&transaction, snapshot.session_id())?;
        event
            .validate_after(previous.as_ref())
            .map_err(|source| PersistenceError::SessionLifecycle { source })?;
        if let Some(stop) = event.round_stop() {
            crate::rounds::stop(&transaction, stop)?;
        }
        if previous.is_some() {
            crate::rounds::read::validate_session_checkpoint(&transaction, snapshot)?;
        }
        if crate::rounds::find_command(&transaction, event.command().command_id())?.is_some()
            && event.round_stop().is_none()
        {
            return Err(PersistenceError::SessionConflict);
        }
        let started = read::timestamp(&transaction, snapshot.started_at())?;
        let ended = snapshot
            .ended_at()
            .map(|time| read::timestamp(&transaction, time))
            .transpose()?;
        match event.command() {
            SessionCommand::Start {
                game_pack_id,
                game_pack_version,
                ..
            } => {
                let busy:bool=transaction.query_row("SELECT EXISTS(SELECT 1 FROM live_sessions WHERE session_state IN ('active','paused'))",[],|row|row.get(0))
                    .map_err(|source|PersistenceError::sql("guard single live session",source))?;
                if busy {
                    return Err(PersistenceError::SessionInUse);
                }
                if pack::load_pack(&transaction, game_pack_id, game_pack_version)?
                    != *snapshot.game_pack()
                {
                    return Err(PersistenceError::SessionConflict);
                }
                transaction.execute("INSERT INTO live_sessions(session_id,package_id,session_state,started_at,ended_at) VALUES (?1,?2,?3,?4,?5)",
                    params![snapshot.session_id().as_str(),snapshot.game_pack().package_id().as_str(),snapshot.state().as_str(),started,ended])
                    .map_err(|source|PersistenceError::sql("persist started session",source))?;
            }
            SessionCommand::Transition { .. } => {
                transaction
                    .execute(
                        "UPDATE live_sessions SET session_state=?2,ended_at=?3 WHERE session_id=?1",
                        params![
                            snapshot.session_id().as_str(),
                            snapshot.state().as_str(),
                            ended
                        ],
                    )
                    .map_err(|source| {
                        PersistenceError::sql("persist session transition", source)
                    })?;
            }
        }
        fault("metadata");
        let payload =
            serde_json::to_string(event).map_err(|source| PersistenceError::Serialization {
                operation: "encode session audit",
                source,
            })?;
        if payload.len() > MAX_JSON_BYTES {
            return Err(PersistenceError::PayloadTooLarge);
        }
        transaction.execute("INSERT INTO session_audit(session_id,session_revision,command_id,event_type,schema_version,event_json,checksum_sha256) VALUES (?1,?2,?3,?4,1,?5,?6)",
            params![snapshot.session_id().as_str(),snapshot.revision().get() as i64,event.command().command_id().as_str(),event.kind().as_str(),payload,checksum(&payload)])
            .map_err(|source|PersistenceError::sql("append session audit",source))?;
        fault("audit");
        if snapshot.state().is_terminal() {
            let payload = serde_json::to_string(snapshot).map_err(|source| {
                PersistenceError::Serialization {
                    operation: "encode final session snapshot",
                    source,
                }
            })?;
            if payload.len() > MAX_JSON_BYTES {
                return Err(PersistenceError::PayloadTooLarge);
            }
            transaction.execute("INSERT INTO session_final_snapshots(session_id,session_revision,schema_version,snapshot_json,checksum_sha256) VALUES (?1,?2,1,?3,?4)",
                params![snapshot.session_id().as_str(),snapshot.revision().get() as i64,payload,checksum(&payload)])
                .map_err(|source|PersistenceError::sql("persist final session snapshot",source))?;
        }
        fault("final");
        crate::runtime_recovery::capture(&transaction, snapshot.session_id())?;
        transaction
            .commit()
            .map_err(|source| PersistenceError::sql("commit session lifecycle", source))?;
        Ok(SessionOutcome {
            event: event.clone(),
            was_replayed: false,
        })
    }
}

fn find_command(
    connection: &Connection,
    id: &CommandId,
) -> Result<Option<SessionEvent>, PersistenceError> {
    let stored:Option<(String,Option<String>,String)>=connection.query_row(
        "SELECT session_id,CASE WHEN length(CAST(event_json AS BLOB))<=?2 THEN event_json END,checksum_sha256 FROM session_audit WHERE command_id=?1",
        params![id.as_str(),MAX_JSON_BYTES as i64],|row|Ok((row.get(0)?,row.get(1)?,row.get(2)?)),
    ).optional().map_err(|source|PersistenceError::sql("lookup durable session command",source))?;
    let Some((session_id, payload, digest)) = stored else {
        return Ok(None);
    };
    let session_id = SessionId::new(session_id)
        .map_err(|source| PersistenceError::PrivacyValidation { source })?;
    read::load_session(connection, &session_id)?.ok_or(PersistenceError::SessionConflict)?;
    let event = read::decode_event(payload, digest)?;
    if event.command().command_id() != id {
        return Err(PersistenceError::SessionConflict);
    }
    Ok(Some(event))
}
#[cfg(test)]
fn fault(phase: &str) {
    if std::env::var("LQS_SESSION_CRASH_PHASE").as_deref() == Ok(phase) {
        std::process::exit(74);
    }
}
#[cfg(not(test))]
fn fault(_: &str) {}
