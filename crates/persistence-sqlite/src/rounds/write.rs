use super::{find_command, read};
use crate::{PersistenceError, event_log::MAX_JSON_BYTES, snapshots::checksum};
use live_quiz_domain::repository::RoundSettlement;
use live_quiz_game_engine::{
    SessionState,
    rounds::{RoundCause, RoundEvent, RoundEventKind, RoundOutcome},
};
use rusqlite::{Transaction, params};

pub(super) fn save(
    transaction: &Transaction<'_>,
    event: &RoundEvent,
    settlement: Option<&RoundSettlement>,
    stopping: bool,
) -> Result<RoundOutcome, PersistenceError> {
    if let Some(id) = event.cause().command_id() {
        if let Some(previous) = find_command(transaction, id)? {
            return if previous.cause() == event.cause() {
                Ok(RoundOutcome {
                    event: previous,
                    was_replayed: true,
                })
            } else {
                Err(PersistenceError::SessionConflict)
            };
        }
        let used: bool = transaction
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM session_audit WHERE command_id=?1)",
                [id.as_str()],
                |row| row.get(0),
            )
            .map_err(|source| PersistenceError::sql("guard round command namespace", source))?;
        if used {
            return Err(PersistenceError::SessionConflict);
        }
    }
    let round = event.checkpoint();
    let before = read::load(transaction, round.session_id())?;
    if let Some(previous) = read::event_at(transaction, round.session_id(), round.sequence().get())?
    {
        return if previous.cause() == event.cause()
            && previous.checkpoint().round_id() == round.round_id()
        {
            Ok(RoundOutcome {
                event: previous,
                was_replayed: true,
            })
        } else {
            Err(PersistenceError::SessionConflict)
        };
    }
    event
        .validate_after(before.as_ref())
        .map_err(|source| PersistenceError::RoundLifecycle { source })?;
    let session = crate::sessions::load_lifecycle(transaction, round.session_id())?
        .ok_or(PersistenceError::SessionConflict)?;
    if session.revision() != round.session_revision()
        || (!stopping && session.state() != SessionState::Active)
        || session.game_pack().package_id() != round.package_id()
    {
        return Err(PersistenceError::SessionConflict);
    }
    if matches!(event.cause(), RoundCause::SessionAborted { .. }) != stopping {
        return Err(PersistenceError::SessionConflict);
    }
    if event.kind() == RoundEventKind::RoundPrepared {
        let requested = super::load_question(transaction, &session, Some(round.question().id()))?;
        if &requested != round.question() {
            return Err(PersistenceError::GamePackUnavailable);
        }
        transaction.execute("INSERT INTO rounds(round_id,session_id,package_id,question_id,round_number,round_state,clock_epoch_id) VALUES (?1,?2,?3,?4,?5,?6,?7)",
            params![round.round_id().as_str(),round.session_id().as_str(),round.package_id().as_str(),round.question().id().as_str(),round.round_number(),read::state_name(round.state()),round.epoch().as_str()])
            .map_err(|source|PersistenceError::sql("insert prepared round",source))?;
    } else {
        transaction.execute("UPDATE rounds SET round_state=?2,accept_from_monotonic_ms=?3,accept_until_monotonic_ms=?4,clock_epoch_id=?5 WHERE round_id=?1",
            params![round.round_id().as_str(),read::state_name(round.state()),round.accept_from().map(|n|n.get() as i64),round.accept_until().map(|n|n.get() as i64),round.epoch().as_str()])
            .map_err(|source|PersistenceError::sql("persist round state",source))?;
    }
    fault("projection", event);
    match (event.kind(), settlement) {
        (RoundEventKind::RoundScored, Some(settlement)) => {
            if settlement.session_id() != round.session_id()
                || settlement.round_id() != round.round_id()
                || round.result() != Some(settlement.result())
                || settlement.leaderboard() != round.leaderboard()
            {
                return Err(PersistenceError::SettlementConflict);
            }
            crate::repository::save_settlement(transaction, settlement)?;
        }
        (RoundEventKind::RoundScored, None) | (_, Some(_)) => {
            return Err(PersistenceError::SettlementConflict);
        }
        _ => {}
    }
    fault("settlement", event);
    if let Some(status) = round.voice_status() {
        let job = round
            .voice_job_id()
            .ok_or(PersistenceError::SessionConflict)?;
        if matches!(
            event.kind(),
            RoundEventKind::RoundScored | RoundEventKind::VoiceReplayed
        ) {
            transaction.execute("INSERT INTO voice_jobs(voice_job_id,session_id,round_id,status) VALUES (?1,?2,?3,?4)",params![job.as_str(),round.session_id().as_str(),round.round_id().as_str(),status.as_str()])
                .map_err(|source|PersistenceError::sql("queue round voice job",source))?;
        } else {
            transaction
                .execute(
                    "UPDATE voice_jobs SET status=?2 WHERE voice_job_id=?1",
                    params![job.as_str(), status.as_str()],
                )
                .map_err(|source| PersistenceError::sql("finish round voice job", source))?;
        }
    }
    fault("voice", event);
    let payload =
        serde_json::to_string(event).map_err(|source| PersistenceError::Serialization {
            operation: "encode round event",
            source,
        })?;
    if payload.len() > MAX_JSON_BYTES {
        return Err(PersistenceError::PayloadTooLarge);
    }
    transaction.execute("INSERT INTO round_audit(session_id,round_sequence,session_revision,round_id,command_id,event_type,schema_version,event_json,checksum_sha256) VALUES (?1,?2,?3,?4,?5,?6,1,?7,?8)",
        params![round.session_id().as_str(),round.sequence().get() as i64,round.session_revision().get() as i64,round.round_id().as_str(),event.cause().command_id().map(|id|id.as_str()),event.kind().as_str(),payload,checksum(&payload)])
        .map_err(|source|PersistenceError::sql("append round audit",source))?;
    fault("audit", event);
    Ok(RoundOutcome {
        event: event.clone(),
        was_replayed: false,
    })
}
#[cfg(test)]
fn fault(phase: &str, event: &RoundEvent) {
    let kind_matches = std::env::var("LQS_ROUND_CRASH_KIND")
        .map(|kind| kind == event.kind().as_str())
        .unwrap_or(true);
    if std::env::var("LQS_ROUND_CRASH_PHASE").as_deref() == Ok(phase) && kind_matches {
        std::process::exit(75);
    }
}
#[cfg(not(test))]
fn fault(_: &str, _: &RoundEvent) {}
