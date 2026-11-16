use crate::{LocalDatabase, PersistenceError};
use live_quiz_domain::repository::{RoundResultRepository, RoundSettlement, SettlementCommit};
use live_quiz_domain::{Platform, RoundId, RoundResult, SessionId};
use rusqlite::{OptionalExtension, TransactionBehavior, params};
use std::collections::BTreeSet;

// Reserved storage event namespace. No caller-supplied JSON or raw platform payload.
const SETTLEMENT_EVENT: &str = "round_result_committed";

impl RoundResultRepository for LocalDatabase {
    type Error = PersistenceError;

    fn commit_round(
        &mut self,
        settlement: &RoundSettlement,
    ) -> Result<SettlementCommit, Self::Error> {
        let payload = serde_json::to_string(settlement).map_err(|source| {
            PersistenceError::Serialization {
                operation: "serialize round settlement",
                source,
            }
        })?;
        let result = serde_json::to_string(settlement.result()).map_err(|source| {
            PersistenceError::Serialization {
                operation: "serialize round result",
                source,
            }
        })?;
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|source| PersistenceError::sql("begin round settlement", source))?;
        let session_id = settlement.session_id().as_str();
        let round_id = settlement.round_id().as_str();
        // Round IDs are globally unique; scope the receipt to the round's owning session.
        let previous: Option<(String, String, Option<String>)> = transaction
            .query_row(
                "SELECT r.session_id, r.result_json, e.payload_json FROM round_results r
             LEFT JOIN event_log e ON e.session_id=r.session_id
                 AND e.event_id=r.round_id AND e.event_type=?2 AND e.schema_version=1
             WHERE r.round_id=?1",
                params![round_id, SETTLEMENT_EVENT],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()
            .map_err(|source| PersistenceError::sql("read settlement receipt", source))?;
        if let Some((stored_session, stored_result, stored_payload)) = previous {
            return if stored_session == session_id
                && stored_result == result
                && stored_payload.as_deref() == Some(&payload)
            {
                Ok(SettlementCommit::AlreadyCommitted)
            } else {
                Err(PersistenceError::SettlementConflict)
            };
        }
        // Reject a stale or foreign leaderboard before replacing the session projection.
        // Exact retries above remain safe even after later rounds have committed.
        let mut applied_round_ids = BTreeSet::new();
        {
            let mut statement = transaction
                .prepare("SELECT round_id FROM round_results WHERE session_id=?1")
                .map_err(|source| PersistenceError::sql("prepare committed rounds", source))?;
            let rounds = statement
                .query_map([session_id], |row| row.get::<_, String>(0))
                .map_err(|source| PersistenceError::sql("read committed rounds", source))?;
            for round in rounds {
                applied_round_ids.insert(
                    round.map_err(|source| {
                        PersistenceError::sql("decode committed round", source)
                    })?,
                );
            }
        }
        applied_round_ids.insert(round_id.to_owned());
        let supplied_round_ids: BTreeSet<String> = settlement
            .leaderboard()
            .applied_round_ids
            .iter()
            .map(|id| id.as_str().to_owned())
            .collect();
        if applied_round_ids != supplied_round_ids {
            return Err(PersistenceError::SettlementConflict);
        }
        transaction
            .execute(
                "INSERT INTO round_results (round_id,session_id,result_json) VALUES (?1,?2,?3)",
                params![round_id, session_id, result],
            )
            .map_err(|source| PersistenceError::sql("insert round result", source))?;
        #[cfg(test)]
        crash_at_test_phase("result");
        // Replace the complete projection; never calculate or increment scores in SQL.
        transaction
            .execute(
                "DELETE FROM leaderboard_entries WHERE session_id=?1",
                [session_id],
            )
            .map_err(|source| PersistenceError::sql("replace leaderboard projection", source))?;
        for participant in &settlement.leaderboard().participants {
            let key = participant.participant.key();
            let total_score = i64::from(participant.total_score.get());
            // Domain caps total response time at 2^53-1, safely inside SQLite's i64.
            let total_response_time = participant.total_correct_response_time_ms.get() as i64;
            transaction.execute(
                "INSERT INTO leaderboard_entries
                 (session_id,platform,platform_user_id,total_score,correct_answers,total_response_time_ms)
                 VALUES (?1,?2,?3,?4,?5,?6)",
                params![session_id, platform_name(key.platform), key.user_id.as_str(),
                    total_score, participant.correct_answers_count.get(), total_response_time],
            ).map_err(|source| PersistenceError::sql("insert leaderboard standing", source))?;
        }
        // IMMEDIATE serializes writers before MAX+1 is read. UTC is audit metadata only.
        #[cfg(test)]
        crash_at_test_phase("leaderboard");
        transaction.execute(
            "INSERT INTO event_log
             (session_id,sequence_number,event_id,event_type,schema_version,occurred_at,payload_json)
             SELECT ?1,COALESCE(MAX(sequence_number),0)+1,?2,?3,1,
                    strftime('%Y-%m-%dT%H:%M:%fZ','now'),?4
             FROM event_log WHERE session_id=?1",
            params![session_id, round_id, SETTLEMENT_EVENT, payload],
        ).map_err(|source| PersistenceError::sql("append settlement receipt", source))?;
        #[cfg(test)]
        crash_at_test_phase("event");
        transaction
            .commit()
            .map_err(|source| PersistenceError::sql("commit round settlement", source))?;
        Ok(SettlementCommit::Committed)
    }

    fn round_result(
        &self,
        session_id: &SessionId,
        round_id: &RoundId,
    ) -> Result<Option<RoundResult>, Self::Error> {
        let stored: Option<String> = self
            .connection
            .query_row(
                "SELECT result_json FROM round_results WHERE session_id=?1 AND round_id=?2",
                params![session_id.as_str(), round_id.as_str()],
                |row| row.get(0),
            )
            .optional()
            .map_err(|source| PersistenceError::sql("read round result", source))?;
        stored
            .map(|json| {
                serde_json::from_str(&json).map_err(|source| PersistenceError::Serialization {
                    operation: "decode stored round result",
                    source,
                })
            })
            .transpose()
    }
}

/// Subprocess fault injection: exit without destructors to exercise SQLite crash recovery.
#[cfg(test)]
fn crash_at_test_phase(phase: &str) {
    if std::env::var("LQS_SETTLEMENT_CRASH_PHASE").as_deref() == Ok(phase) {
        std::process::exit(71);
    }
}

fn platform_name(platform: Platform) -> &'static str {
    match platform {
        Platform::Youtube => "youtube",
        Platform::Tiktok => "tiktok",
        Platform::Simulator => "simulator",
    }
}
