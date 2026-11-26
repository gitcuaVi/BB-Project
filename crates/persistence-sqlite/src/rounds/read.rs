use crate::{PersistenceError, event_log::MAX_JSON_BYTES, snapshots::checksum};
use live_quiz_domain::{RoundState, SessionId};
use live_quiz_game_engine::{
    SessionSnapshot,
    rounds::{RoundCheckpoint, RoundEvent},
};
use rusqlite::{Connection, OptionalExtension, params};

struct StoredRoundEvent {
    sequence: i64,
    round_id: String,
    revision: i64,
    kind: String,
    version: i64,
    payload: Option<String>,
    digest: String,
}
impl StoredRoundEvent {
    fn read(row: &rusqlite::Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            sequence: row.get(0)?,
            round_id: row.get(1)?,
            revision: row.get(2)?,
            kind: row.get(3)?,
            version: row.get(4)?,
            payload: row.get(5)?,
            digest: row.get(6)?,
        })
    }
}

pub(super) fn decode(
    payload: Option<String>,
    digest: String,
) -> Result<RoundEvent, PersistenceError> {
    let payload = payload.ok_or(PersistenceError::PayloadTooLarge)?;
    if checksum(&payload) != digest {
        return Err(PersistenceError::RecoveryIntegrity {
            operation: "round audit checksum",
        });
    }
    serde_json::from_str(&payload).map_err(|source| PersistenceError::Serialization {
        operation: "decode round event",
        source,
    })
}
pub(crate) fn load(
    connection: &Connection,
    id: &SessionId,
) -> Result<Option<RoundCheckpoint>, PersistenceError> {
    let mut statement=connection.prepare("SELECT round_sequence,round_id,session_revision,event_type,schema_version,CASE WHEN length(CAST(event_json AS BLOB))<=?2 THEN event_json END,checksum_sha256 FROM round_audit WHERE session_id=?1 ORDER BY round_sequence")
        .map_err(|source|PersistenceError::sql("prepare round audit replay",source))?;
    let mut rows = statement
        .query(params![id.as_str(), MAX_JSON_BYTES as i64])
        .map_err(|source| PersistenceError::sql("read round audit", source))?;
    let mut previous: Option<RoundCheckpoint> = None;
    let mut voices = std::collections::BTreeMap::new();
    while let Some(row) = rows
        .next()
        .map_err(|source| PersistenceError::sql("read round event", source))?
    {
        let StoredRoundEvent {
            sequence,
            round_id,
            revision,
            kind,
            version,
            payload,
            digest,
        } = StoredRoundEvent::read(row)
            .map_err(|source| PersistenceError::sql("decode round audit row", source))?;
        let event = decode(payload, digest)?;
        let round = event.checkpoint();
        if version != 1
            || round.session_id() != id
            || round.sequence().get() != sequence as u64
            || round.round_id().as_str() != round_id
            || round.session_revision().get() != revision as u64
            || event.kind().as_str() != kind
        {
            return Err(PersistenceError::SessionConflict);
        }
        event
            .validate_after(previous.as_ref())
            .map_err(|source| PersistenceError::RoundLifecycle { source })?;
        if let (Some(job), Some(status)) = (round.voice_job_id(), round.voice_status()) {
            voices.insert(
                job.as_str().to_owned(),
                (round.round_id().as_str().to_owned(), status),
            );
        }
        previous = Some(round.clone());
    }
    if let Some(round) = &previous {
        validate_projection(connection, round)?;
        validate_voices(connection, id, &voices)?;
        validate_board(connection, round)?;
    } else {
        let exists: bool = connection
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM rounds WHERE session_id=?1)",
                [id.as_str()],
                |row| row.get(0),
            )
            .map_err(|source| PersistenceError::sql("check missing round audit", source))?;
        if exists {
            return Err(PersistenceError::RecoveryIntegrity {
                operation: "round projection has no audit",
            });
        }
    }
    Ok(previous)
}
fn validate_projection(
    connection: &Connection,
    round: &RoundCheckpoint,
) -> Result<(), PersistenceError> {
    let matches:bool=connection.query_row("SELECT EXISTS(SELECT 1 FROM rounds WHERE session_id=?1 AND round_id=?2 AND package_id=?3 AND question_id=?4 AND round_number=?5 AND round_state=?6 AND clock_epoch_id=?7 AND accept_from_monotonic_ms IS ?8 AND accept_until_monotonic_ms IS ?9)",
        params![round.session_id().as_str(),round.round_id().as_str(),round.package_id().as_str(),round.question().id().as_str(),round.round_number(),state_name(round.state()),round.epoch().as_str(),round.accept_from().map(|n|n.get() as i64),round.accept_until().map(|n|n.get() as i64)],|row|row.get(0))
        .map_err(|source|PersistenceError::sql("verify round projection",source))?;
    if !matches {
        return Err(PersistenceError::RecoveryIntegrity {
            operation: "round metadata differs from audit",
        });
    }
    Ok(())
}
fn validate_voices(
    connection: &Connection,
    session: &SessionId,
    expected: &std::collections::BTreeMap<
        String,
        (String, live_quiz_game_engine::rounds::VoiceCompletion),
    >,
) -> Result<(), PersistenceError> {
    let mut statement = connection
        .prepare("SELECT voice_job_id,round_id,status FROM voice_jobs WHERE session_id=?1")
        .map_err(|source| PersistenceError::sql("prepare voice projection validation", source))?;
    let rows = statement
        .query_map([session.as_str()], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
            ))
        })
        .map_err(|source| PersistenceError::sql("read voice projections", source))?;
    let mut count = 0;
    for row in rows {
        let (job, round, status) =
            row.map_err(|source| PersistenceError::sql("decode voice projection", source))?;
        if !expected
            .get(&job)
            .is_some_and(|(root, completion)| root == &round && completion.as_str() == status)
        {
            return Err(PersistenceError::RecoveryIntegrity {
                operation: "voice job differs from round audit",
            });
        }
        count += 1;
    }
    if count != expected.len() {
        return Err(PersistenceError::RecoveryIntegrity {
            operation: "voice job missing from projection",
        });
    }
    Ok(())
}
fn validate_board(
    connection: &Connection,
    round: &RoundCheckpoint,
) -> Result<(), PersistenceError> {
    let recovered = crate::recovery::recover(connection, round.session_id())?;
    let expected = recovered.state.leaderboard();
    let board = round.leaderboard();
    if expected.applied_round_ids != board.applied_round_ids {
        return Err(PersistenceError::SessionConflict);
    }
    for entry in &expected.participants {
        let current = board
            .participants
            .iter()
            .find(|p| p.participant.key() == entry.participant.key())
            .ok_or(PersistenceError::SessionConflict)?;
        if current.total_score != entry.total_score
            || current.correct_answers_count != entry.correct_answers_count
            || current.total_correct_response_time_ms != entry.total_correct_response_time_ms
        {
            return Err(PersistenceError::SessionConflict);
        }
    }
    for entry in &board.participants {
        if entry.correct_answers_count.get() > 0
            && !expected
                .participants
                .iter()
                .any(|p| p.participant.key() == entry.participant.key())
        {
            return Err(PersistenceError::SessionConflict);
        }
    }
    if let Some(result) = round.result() {
        if recovered.state.results().get(round.round_id()) != Some(result) {
            return Err(PersistenceError::SessionConflict);
        }
    }
    Ok(())
}
pub(crate) fn merge(
    connection: &Connection,
    snapshot: SessionSnapshot,
) -> Result<SessionSnapshot, PersistenceError> {
    match load(connection, snapshot.session_id())? {
        Some(round) => snapshot
            .with_round_checkpoint(&round)
            .map_err(|source| PersistenceError::RoundLifecycle { source }),
        None => {
            if snapshot.round_sequence().get() == 0 {
                Ok(snapshot)
            } else {
                Err(PersistenceError::SessionConflict)
            }
        }
    }
}
pub(crate) fn validate_session_checkpoint(
    connection: &Connection,
    snapshot: &SessionSnapshot,
) -> Result<(), PersistenceError> {
    let round = load(connection, snapshot.session_id())?;
    let sequence = round.as_ref().map(|r| r.sequence().get()).unwrap_or(0);
    if snapshot.round_sequence().get() != sequence {
        return Err(PersistenceError::SessionConflict);
    }
    if let Some(round) = round {
        if (snapshot.state().is_terminal()
            || snapshot.state() == live_quiz_game_engine::SessionState::Paused)
            && !round.is_finished()
        {
            return Err(PersistenceError::SessionConflict);
        }
        if !snapshot.state().is_terminal() && snapshot.round_state() != round.state() {
            return Err(PersistenceError::SessionConflict);
        }
        if snapshot.leaderboard().applied_round_ids != round.leaderboard().applied_round_ids {
            return Err(PersistenceError::SessionConflict);
        }
        for entry in &round.leaderboard().participants {
            let current = snapshot
                .leaderboard()
                .participants
                .iter()
                .find(|p| p.participant.key() == entry.participant.key())
                .ok_or(PersistenceError::SessionConflict)?;
            if current.join_order != entry.join_order
                || current.total_score != entry.total_score
                || current.correct_answers_count != entry.correct_answers_count
                || current.total_correct_response_time_ms != entry.total_correct_response_time_ms
            {
                return Err(PersistenceError::SessionConflict);
            }
        }
    }
    Ok(())
}
pub(super) fn event_at(
    connection: &Connection,
    id: &SessionId,
    sequence: u64,
) -> Result<Option<RoundEvent>, PersistenceError> {
    let stored:Option<(Option<String>,String)>=connection.query_row("SELECT CASE WHEN length(CAST(event_json AS BLOB))<=?3 THEN event_json END,checksum_sha256 FROM round_audit WHERE session_id=?1 AND round_sequence=?2",params![id.as_str(),sequence as i64,MAX_JSON_BYTES as i64],|row|Ok((row.get(0)?,row.get(1)?)))
        .optional().map_err(|source|PersistenceError::sql("lookup round sequence",source))?;
    stored.map(|(p, d)| decode(p, d)).transpose()
}
pub(super) fn state_name(state: RoundState) -> &'static str {
    match state {
        RoundState::Idle => "idle",
        RoundState::Preparing => "preparing",
        RoundState::Countdown => "countdown",
        RoundState::AcceptingAnswers => "accepting_answers",
        RoundState::Scoring => "scoring",
        RoundState::Announcing => "announcing",
        RoundState::ShowingResult => "showing_result",
    }
}
