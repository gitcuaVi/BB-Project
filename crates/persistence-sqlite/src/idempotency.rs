use crate::{LocalDatabase, PersistenceError};
use live_quiz_game_engine::idempotency::{EventClaimOutcome, EventDedupStore, PlatformEventClaim};
use rusqlite::{TransactionBehavior, params};

impl EventDedupStore for LocalDatabase {
    fn claim_platform_event(
        &mut self,
        claim: &PlatformEventClaim,
    ) -> Result<EventClaimOutcome, Self::Error> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|source| PersistenceError::sql("begin platform event claim", source))?;
        let current: bool = transaction.query_row(
            "SELECT EXISTS(SELECT 1 FROM live_sessions s WHERE s.session_id=?1 AND s.session_state IN ('active','paused') AND (SELECT MAX(session_revision) FROM session_audit WHERE session_id=s.session_id)=?2 AND COALESCE((SELECT MAX(round_sequence) FROM round_audit WHERE session_id=s.session_id),0)=?3)",
            params![claim.session_id.as_str(),claim.session_revision.get() as i64,claim.round_sequence.get() as i64],|row| row.get(0))
            .map_err(|source| PersistenceError::sql("guard event claim owner", source))?;
        if !current {
            return Err(PersistenceError::SessionConflict);
        }
        let inserted = transaction.execute(
            "INSERT INTO platform_events(session_id,platform,event_id,event_type,clock_epoch_id,received_monotonic_ms) VALUES (?1,?2,?3,?4,?5,?6) ON CONFLICT(platform,event_id) DO NOTHING",
            params![claim.session_id.as_str(),crate::repository::platform_name(claim.platform),claim.event_id.as_str(),claim.event_type_name(),claim.epoch.as_str(),claim.received_at.get() as i64])
            .map_err(|source| PersistenceError::sql("claim platform event identity", source))?;
        fault();
        transaction
            .commit()
            .map_err(|source| PersistenceError::sql("commit platform event claim", source))?;
        Ok(if inserted == 1 {
            EventClaimOutcome::Claimed
        } else {
            EventClaimOutcome::Duplicate
        })
    }
}
#[cfg(test)]
fn fault() {
    if std::env::var("LQS_EVENT_CLAIM_CRASH").as_deref() == Ok("before_commit") {
        std::process::exit(76);
    }
}
#[cfg(not(test))]
fn fault() {}
