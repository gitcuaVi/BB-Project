use super::policy::read_policy;
use super::{
    LocalResetReport, RetentionBatchReport, RetentionBatchSize, RetentionTime, SessionDeletion,
};
use crate::{LocalDatabase, PersistenceError};
use live_quiz_domain::SessionId;
use rusqlite::{OptionalExtension, Transaction, TransactionBehavior, params};

// unixepoch(...,'subsec') preserves fractional seconds at the cutoff. Invalid dates yield NULL.
const EXPIRED_SESSIONS: &str = "SELECT session_id FROM live_sessions
    WHERE session_state IN ('completed','aborted') AND ended_at IS NOT NULL
      AND unixepoch(ended_at,'subsec')<=?1 ORDER BY ended_at,session_id LIMIT ?2";

impl LocalDatabase {
    /// One bounded batch; the application schedules/cancels between calls on its worker.
    /// Deletes whole terminal sessions so retained journals remain replayable.
    pub fn purge_expired_sessions(
        &mut self,
        now: RetentionTime,
        batch_size: RetentionBatchSize,
    ) -> Result<RetentionBatchReport, PersistenceError> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|source| PersistenceError::sql("begin retention batch", source))?;
        let hours = read_policy(&transaction)?.completed_session_retention_hours();
        // A negative cutoff retains sessions when the injected clock precedes the window.
        let cutoff = now.unix_seconds() as i64 - i64::from(hours) * 3600;
        let session_ids = expired_ids(&transaction, cutoff, batch_size.get())?;
        for session_id in &session_ids {
            transaction
                .execute(
                    "DELETE FROM live_sessions WHERE session_id=?1",
                    [session_id],
                )
                .map_err(|source| PersistenceError::sql("delete expired session", source))?;
            crash_before_privacy_commit();
        }
        let has_more_expired_sessions = !expired_ids(&transaction, cutoff, 1)?.is_empty();
        transaction
            .commit()
            .map_err(|source| PersistenceError::sql("commit retention batch", source))?;
        Ok(RetentionBatchReport {
            deleted_sessions: session_ids.len(),
            has_more_expired_sessions,
        })
    }

    /// Idempotent logical deletion; callers must finish/abort through the Engine first.
    pub fn delete_local_session(
        &mut self,
        session_id: &SessionId,
    ) -> Result<SessionDeletion, PersistenceError> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|source| PersistenceError::sql("begin local session deletion", source))?;
        let state: Option<String> = transaction
            .query_row(
                "SELECT session_state FROM live_sessions WHERE session_id=?1",
                [session_id.as_str()],
                |row| row.get(0),
            )
            .optional()
            .map_err(|source| PersistenceError::sql("read session deletion guard", source))?;
        match state.as_deref() {
            None => return Ok(SessionDeletion::AlreadyAbsent),
            Some("completed" | "aborted") => {}
            Some(_) => return Err(PersistenceError::SessionInUse),
        }
        transaction
            .execute(
                "DELETE FROM live_sessions WHERE session_id=?1",
                [session_id.as_str()],
            )
            .map_err(|source| PersistenceError::sql("delete local session", source))?;
        crash_before_privacy_commit();
        transaction
            .commit()
            .map_err(|source| PersistenceError::sql("commit local session deletion", source))?;
        Ok(SessionDeletion::Deleted)
    }

    /// Logical reset of local rows/settings, retaining schema and migration journal.
    /// OS vault credentials, cloud data, export files and filesystem backups are separate.
    pub fn delete_all_local_data(&mut self) -> Result<LocalResetReport, PersistenceError> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|source| PersistenceError::sql("begin local data reset", source))?;
        let is_in_use: bool = transaction.query_row(
            "SELECT EXISTS(SELECT 1 FROM live_sessions WHERE session_state NOT IN ('completed','aborted'))",
            [], |row| row.get(0),
        ).map_err(|source| PersistenceError::sql("read local reset guard", source))?;
        if is_in_use {
            return Err(PersistenceError::SessionInUse);
        }
        let deleted_sessions = transaction
            .execute("DELETE FROM live_sessions", [])
            .map_err(|source| PersistenceError::sql("reset local sessions", source))?;
        crash_before_privacy_commit();
        let deleted_packages = transaction
            .execute("DELETE FROM content_packages", [])
            .map_err(|source| PersistenceError::sql("reset content cache", source))?;
        let deleted_accounts = transaction
            .execute("DELETE FROM cloud_accounts", [])
            .map_err(|source| PersistenceError::sql("reset account metadata", source))?;
        transaction
            .execute("DELETE FROM catalog_source", [])
            .map_err(|source| PersistenceError::sql("reset Cloud catalog and cursors", source))?;
        transaction
            .execute_batch(
                "DELETE FROM app_settings; INSERT INTO app_settings(singleton) VALUES (1);",
            )
            .map_err(|source| PersistenceError::sql("reset settings", source))?;
        transaction
            .commit()
            .map_err(|source| PersistenceError::sql("commit local data reset", source))?;
        Ok(LocalResetReport {
            deleted_sessions,
            deleted_packages,
            deleted_accounts,
        })
    }
}

fn expired_ids(
    transaction: &Transaction<'_>,
    cutoff: i64,
    batch_size: u32,
) -> Result<Vec<String>, PersistenceError> {
    let mut statement = transaction
        .prepare(EXPIRED_SESSIONS)
        .map_err(|source| PersistenceError::sql("prepare expired sessions", source))?;
    statement
        .query_map(params![cutoff, batch_size], |row| row.get(0))
        .map_err(|source| PersistenceError::sql("read expired sessions", source))?
        .collect::<rusqlite::Result<Vec<String>>>()
        .map_err(|source| PersistenceError::sql("decode expired session IDs", source))
}

#[cfg(test)]
fn crash_before_privacy_commit() {
    if std::env::var("LQS_PRIVACY_CRASH").as_deref() == Ok("before_commit") {
        std::process::exit(73);
    }
}

#[cfg(not(test))]
fn crash_before_privacy_commit() {}
