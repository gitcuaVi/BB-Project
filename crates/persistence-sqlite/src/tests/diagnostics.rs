use super::{
    TestResult,
    sessions::{abort, change, seed_pack, start, time},
};
use crate::{
    LocalDatabase,
    diagnostics::{MAX_TRANSITIONS, StateTransitions},
};
use live_quiz_domain::{DurationMs, MonotonicMs, SessionId, ids::ClockEpochId};
use live_quiz_game_engine::{rounds::*, *};

#[test]
fn a_new_database_has_no_transitions() -> TestResult {
    assert_eq!(
        LocalDatabase::in_memory()?.state_transitions()?,
        StateTransitions::default()
    );
    Ok(())
}

#[test]
fn transitions_are_listed_oldest_first_without_question_content() -> TestResult {
    let database = LocalDatabase::in_memory()?;
    seed_pack(&database)?;
    let mut engine = SessionEngine::open(database)?;
    engine.execute(start("session-1")?, time()?)?;
    engine.execute(
        change("pause", "session-1", SessionTransition::Pause)?,
        time()?,
    )?;
    engine.execute(
        change("resume", "session-1", SessionTransition::Resume)?,
        time()?,
    )?;
    engine.execute_round(
        RoundCommand::Prepare {
            command_id: CommandId::new("round-1")?,
            session_id: SessionId::new("session-1")?,
            question_id: None,
        },
        RoundClock {
            epoch: ClockEpochId::new("epoch-1")?,
            now: MonotonicMs::new(0)?,
        },
        RoundTiming::new(DurationMs::new(3000)?, DurationMs::new(15000)?)?,
    )?;
    engine.execute(abort("session-1")?, time()?)?;
    let transitions = engine.into_store().state_transitions()?;

    let kinds: Vec<_> = transitions
        .sessions
        .iter()
        .map(|record| (record.session_revision, record.event_type.as_str()))
        .collect();
    assert_eq!(
        kinds,
        [
            (1, "session_started"),
            (2, "session_paused"),
            (3, "session_resumed"),
            (4, "session_aborted")
        ]
    );
    assert_eq!(
        transitions.sessions[0].occurred_at.as_deref(),
        Some("2026-11-16T00:00:00.000Z")
    );
    let rounds: Vec<_> = transitions
        .rounds
        .iter()
        .map(|record| record.event_type.as_str())
        .collect();
    assert_eq!(rounds, ["round_prepared", "round_stopped"]);
    assert_eq!(transitions.rounds[0].round_id, "round-1");
    let text = serde_json::to_string(&transitions)?;
    for hidden in ["question", "lighter", "command", "snapshot"] {
        assert!(!text.contains(hidden), "{hidden} leaked");
    }
    Ok(())
}

#[test]
fn only_the_latest_transitions_are_kept_and_an_unreadable_time_is_not_an_error() -> TestResult {
    let database = LocalDatabase::in_memory()?;
    super::seed_session(&database)?;
    let last = i64::from(MAX_TRANSITIONS) + 5;
    for revision in 1..=last {
        database.connection.execute(
            "INSERT INTO session_audit(session_id,session_revision,command_id,event_type,schema_version,event_json,checksum_sha256)
             VALUES ('session-1',?1,'command-'||?1,'session_paused',1,'{\"occurred_at\":\"damaged\"}',?2)",
            rusqlite::params![revision, "a".repeat(64)],
        )?;
    }
    let sessions = database.state_transitions()?.sessions;
    assert_eq!(sessions.len(), MAX_TRANSITIONS as usize);
    assert_eq!(sessions[0].session_revision, 6);
    assert_eq!(sessions.last().map(|r| r.session_revision), Some(last));
    assert_eq!(sessions[0].occurred_at, None);
    Ok(())
}
