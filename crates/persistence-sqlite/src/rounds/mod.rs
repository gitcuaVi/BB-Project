pub(crate) mod read;
mod write;

use crate::{LocalDatabase, PersistenceError, event_log::MAX_JSON_BYTES};
use live_quiz_domain::repository::RoundSettlement;
use live_quiz_domain::{Question, QuestionId, SessionId};
use live_quiz_game_engine::{
    CommandId, SessionSnapshot,
    rounds::{RoundEvent, RoundOutcome, RoundStore},
};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};

impl RoundStore for LocalDatabase {
    fn find_round_command(&mut self, id: &CommandId) -> Result<Option<RoundEvent>, Self::Error> {
        let transaction = self
            .connection
            .transaction()
            .map_err(|source| PersistenceError::sql("begin round command lookup", source))?;
        let event = find_command(&transaction, id)?;
        transaction
            .commit()
            .map_err(|source| PersistenceError::sql("finish round command lookup", source))?;
        Ok(event)
    }
    fn load_round_question(
        &mut self,
        session: &SessionSnapshot,
        requested: Option<&QuestionId>,
    ) -> Result<Question, Self::Error> {
        load_question(&self.connection, session, requested)
    }
    fn commit_round_event(
        &mut self,
        event: &RoundEvent,
        settlement: Option<&RoundSettlement>,
    ) -> Result<RoundOutcome, Self::Error> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|source| PersistenceError::sql("begin round transition", source))?;
        let outcome = write::save(&transaction, event, settlement, false)?;
        if !outcome.was_replayed {
            crate::runtime_recovery::capture(&transaction, event.checkpoint().session_id())?;
        }
        transaction
            .commit()
            .map_err(|source| PersistenceError::sql("commit round transition", source))?;
        Ok(outcome)
    }
}
pub(crate) fn find_command(
    connection: &Connection,
    id: &CommandId,
) -> Result<Option<RoundEvent>, PersistenceError> {
    let stored: Option<(String, i64)> = connection
        .query_row(
            "SELECT session_id,round_sequence FROM round_audit WHERE command_id=?1",
            [id.as_str()],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .map_err(|source| PersistenceError::sql("lookup round command", source))?;
    let Some((id, sequence)) = stored else {
        return Ok(None);
    };
    let id = SessionId::new(id).map_err(|source| PersistenceError::PrivacyValidation { source })?;
    read::load(connection, &id)?.ok_or(PersistenceError::SessionConflict)?;
    read::event_at(connection, &id, sequence as u64)
}
pub(crate) fn stop(
    transaction: &rusqlite::Transaction<'_>,
    event: &RoundEvent,
) -> Result<(), PersistenceError> {
    write::save(transaction, event, None, true)?;
    Ok(())
}

fn load_question(
    connection: &Connection,
    session: &SessionSnapshot,
    requested: Option<&QuestionId>,
) -> Result<Question, PersistenceError> {
    let mut statement=connection.prepare("SELECT q.question_id,CASE WHEN length(CAST(q.question_json AS BLOB))<=?4 THEN q.question_json END FROM questions q WHERE q.package_id=?1 AND (?2 IS NULL OR q.question_id=?2) AND NOT EXISTS(SELECT 1 FROM rounds r WHERE r.session_id=?3 AND r.question_id=q.question_id) ORDER BY q.position")
        .map_err(|source|PersistenceError::sql("prepare next pinned question",source))?;
    let mut rows = statement
        .query(params![
            session.game_pack().package_id().as_str(),
            requested.map(|id| id.as_str()),
            session.session_id().as_str(),
            MAX_JSON_BYTES as i64
        ])
        .map_err(|source| PersistenceError::sql("load next pinned question", source))?;
    while let Some(row) = rows
        .next()
        .map_err(|source| PersistenceError::sql("read next question", source))?
    {
        let id: String = row
            .get(0)
            .map_err(|source| PersistenceError::sql("decode question ID", source))?;
        let payload: Option<String> = row
            .get(1)
            .map_err(|source| PersistenceError::sql("decode question content", source))?;
        let question: Question = serde_json::from_str(
            &payload.ok_or(PersistenceError::PayloadTooLarge)?,
        )
        .map_err(|source| PersistenceError::Serialization {
            operation: "validate next question",
            source,
        })?;
        if question.id().as_str() != id {
            return Err(PersistenceError::GamePackUnavailable);
        }
        if question.is_enabled() {
            return Ok(question);
        }
    }
    Err(PersistenceError::GamePackUnavailable)
}
