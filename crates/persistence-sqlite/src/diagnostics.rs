//! State transitions for the support bundle (08.06).
//!
//! The audit payloads also hold viewers, answers and questions. These queries name the few
//! columns they return, so none of that can reach a bundle.

use crate::{LocalDatabase, PersistenceError};
use rusqlite::Row;
use serde::Serialize;

/// Most recent transitions kept per list: several evenings of play, still a small file.
pub const MAX_TRANSITIONS: u32 = 500;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SessionTransitionRecord {
    pub session_id: String,
    pub session_revision: i64,
    pub event_type: String,
    /// UTC. `None` when the stored payload has no readable time.
    pub occurred_at: Option<String>,
}

/// Rounds run on the monotonic clock, so they carry an order instead of a wall-clock time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RoundTransitionRecord {
    pub session_id: String,
    pub session_revision: i64,
    pub round_sequence: i64,
    pub round_id: String,
    pub event_type: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct StateTransitions {
    pub sessions: Vec<SessionTransitionRecord>,
    pub rounds: Vec<RoundTransitionRecord>,
}

impl LocalDatabase {
    /// The latest transitions, oldest first. Payloads are not verified: a damaged session is
    /// exactly when a bundle is needed.
    pub fn state_transitions(&self) -> Result<StateTransitions, PersistenceError> {
        Ok(StateTransitions {
            sessions: self.latest(
                "read session transitions",
                "SELECT session_id,session_revision,event_type,
                        CASE json_type(event_json,'$.occurred_at') WHEN 'integer' THEN
                            strftime('%Y-%m-%dT%H:%M:%fZ',
                                     json_extract(event_json,'$.occurred_at')/1000.0,'unixepoch')
                        END
                 FROM session_audit ORDER BY rowid DESC LIMIT ?1",
                |row| {
                    Ok(SessionTransitionRecord {
                        session_id: row.get(0)?,
                        session_revision: row.get(1)?,
                        event_type: row.get(2)?,
                        occurred_at: row.get(3)?,
                    })
                },
            )?,
            rounds: self.latest(
                "read round transitions",
                "SELECT session_id,session_revision,round_sequence,round_id,event_type
                 FROM round_audit ORDER BY rowid DESC LIMIT ?1",
                |row| {
                    Ok(RoundTransitionRecord {
                        session_id: row.get(0)?,
                        session_revision: row.get(1)?,
                        round_sequence: row.get(2)?,
                        round_id: row.get(3)?,
                        event_type: row.get(4)?,
                    })
                },
            )?,
        })
    }

    fn latest<T>(
        &self,
        operation: &'static str,
        sql: &str,
        read: impl FnMut(&Row<'_>) -> rusqlite::Result<T>,
    ) -> Result<Vec<T>, PersistenceError> {
        let mut records = self
            .connection
            .prepare(sql)
            .and_then(|mut statement| {
                statement
                    .query_map([MAX_TRANSITIONS], read)?
                    .collect::<rusqlite::Result<Vec<T>>>()
            })
            .map_err(|source| PersistenceError::sql(operation, source))?;
        records.reverse();
        Ok(records)
    }
}
