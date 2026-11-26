mod durability;
mod integrity;
mod voice_replay;
use super::{
    TestResult,
    sessions::{abort, count, seed_pack, start, time},
};
use crate::LocalDatabase;
use live_quiz_domain::{
    AnswerEvent, AnswerText, DisplayName, DurationMs, EventId, MonotonicMs, Participant,
    ParticipantKey, Platform, RoundId, RoundState, SessionId, UserId, ids::ClockEpochId,
};
use live_quiz_game_engine::{recovery::*, rounds::*, *};

fn clock(ms: u64) -> Result<RoundClock, live_quiz_domain::ValidationError> {
    Ok(RoundClock {
        epoch: ClockEpochId::new("epoch-1")?,
        now: MonotonicMs::new(ms)?,
    })
}
fn prepare() -> Result<RoundCommand, live_quiz_domain::ValidationError> {
    Ok(RoundCommand::Prepare {
        command_id: CommandId::new("round-1")?,
        session_id: SessionId::new("session-1")?,
        question_id: None,
    })
}
fn participant() -> Result<Participant, live_quiz_domain::ValidationError> {
    Ok(Participant::new(
        ParticipantKey {
            platform: Platform::Simulator,
            user_id: UserId::new("viewer")?,
        },
        DisplayName::new("Viewer")?,
        None,
    ))
}
fn at(
    database: LocalDatabase,
    state: RoundState,
) -> Result<SessionEngine<LocalDatabase>, Box<dyn std::error::Error>> {
    let mut engine = SessionEngine::open(database)?;
    engine.execute(start("session-1")?, time()?)?;
    if state == RoundState::Idle {
        return Ok(engine);
    }
    engine.execute_round(prepare()?, clock(0)?, RoundTiming::standard()?)?;
    if state == RoundState::Preparing {
        return Ok(engine);
    }
    engine.execute_round(
        RoundCommand::Start {
            command_id: CommandId::new("round-start")?,
            session_id: SessionId::new("session-1")?,
            round_id: RoundId::new("round-1")?,
        },
        clock(0)?,
        RoundTiming::standard()?,
    )?;
    if state == RoundState::Countdown {
        return Ok(engine);
    }
    engine.poll_round(clock(3000)?)?;
    engine.admit_answer(
        AnswerEvent::new(
            EventId::new("answer")?,
            RoundId::new("round-1")?,
            participant()?,
            AnswerText::new("lighter")?,
            MonotonicMs::new(3000)?,
        ),
        &clock(0)?.epoch,
    )?;
    if state == RoundState::AcceptingAnswers {
        return Ok(engine);
    }
    engine.poll_round(clock(13001)?)?;
    if state == RoundState::Scoring {
        return Ok(engine);
    }
    engine.poll_round(clock(13001)?)?;
    if state == RoundState::ShowingResult {
        engine.finish_round_voice(
            &RoundId::new("round-1")?,
            VoiceCompletion::Completed,
            clock(13002)?,
        )?;
    }
    Ok(engine)
}

#[test]
fn restore_detects_each_interrupted_state_without_resuming_or_replaying_audio() -> TestResult {
    for state in [
        RoundState::Idle,
        RoundState::Preparing,
        RoundState::Countdown,
        RoundState::AcceptingAnswers,
        RoundState::Scoring,
        RoundState::Announcing,
        RoundState::ShowingResult,
    ] {
        let database = LocalDatabase::in_memory()?;
        seed_pack(&database)?;
        let mut engine = at(database, state)?;
        engine.checkpoint_runtime()?;
        let before = engine.snapshot().ok_or("snapshot")?;
        let (mut restored, report) = SessionEngine::restore(engine.into_store())?;
        assert_eq!(restored.snapshot(), Some(before));
        let report = report.ok_or("report")?;
        assert!(report.selected_snapshot.is_some());
        assert_eq!(report.replayed_transitions, 0);
        let unfinished = !matches!(state, RoundState::Idle | RoundState::ShowingResult);
        assert_eq!(restored.needs_round_recovery(), unfinished);
        if unfinished {
            assert!(restored.poll_round(clock(99999)?).is_err());
        }
    }
    Ok(())
}

#[test]
fn continue_discards_only_unsettled_round_and_is_durable_idempotent() -> TestResult {
    for state in [
        RoundState::Preparing,
        RoundState::Countdown,
        RoundState::AcceptingAnswers,
        RoundState::Scoring,
        RoundState::Announcing,
    ] {
        let database = LocalDatabase::in_memory()?;
        seed_pack(&database)?;
        let mut engine = at(database, state)?;
        engine.checkpoint_runtime()?;
        let points = engine.snapshot().ok_or("snapshot")?.leaderboard().clone();
        let (mut engine, _) = SessionEngine::restore(engine.into_store())?;
        let first = engine
            .continue_recovered(CommandId::new("continue")?)?
            .ok_or("outcome")?;
        assert!(!first.was_replayed);
        assert!(!engine.needs_round_recovery());
        assert_eq!(engine.snapshot().ok_or("snapshot")?.leaderboard(), &points);
        assert_eq!(
            engine.snapshot().ok_or("snapshot")?.round_state(),
            if state == RoundState::Announcing {
                RoundState::ShowingResult
            } else {
                RoundState::Idle
            }
        );
        let (mut engine, _) = SessionEngine::restore(engine.into_store())?;
        let duplicate = engine
            .continue_recovered(CommandId::new("continue")?)?
            .ok_or("receipt")?;
        assert!(duplicate.was_replayed);
        assert_eq!(duplicate.event, first.event);
        let database = engine.into_store();
        assert_eq!(
            count(&database, "round_results")?,
            if state == RoundState::Announcing {
                1
            } else {
                0
            }
        );
        if state == RoundState::Announcing {
            assert_eq!(
                database
                    .connection
                    .query_row("SELECT status FROM voice_jobs", [], |row| row
                        .get::<_, String>(0))?,
                "cancelled"
            );
        }
    }
    Ok(())
}

#[test]
fn terminate_recovery_is_atomic_and_retains_committed_scores() -> TestResult {
    for state in [RoundState::AcceptingAnswers, RoundState::Announcing] {
        let database = LocalDatabase::in_memory()?;
        seed_pack(&database)?;
        let mut engine = at(database, state)?;
        engine.checkpoint_runtime()?;
        let points = engine.snapshot().ok_or("snapshot")?.leaderboard().clone();
        let (mut engine, _) = SessionEngine::restore(engine.into_store())?;
        let first = engine.terminate_recovered(CommandId::new("terminate")?, time()?)?;
        assert_eq!(
            engine.snapshot().ok_or("snapshot")?.state(),
            SessionState::Aborted
        );
        assert_eq!(engine.snapshot().ok_or("snapshot")?.leaderboard(), &points);
        assert!(
            engine
                .terminate_recovered(CommandId::new("terminate")?, time()?)?
                .was_replayed
        );
        assert_eq!(first.event.snapshot().state(), SessionState::Aborted);
        let (engine, report) = SessionEngine::restore(engine.into_store())?;
        assert!(report.is_none());
        assert!(engine.snapshot().is_none());
    }
    Ok(())
}

#[test]
fn replay_tail_from_old_snapshot_matches_results_and_leaderboard() -> TestResult {
    let database = LocalDatabase::in_memory()?;
    seed_pack(&database)?;
    let engine = at(database, RoundState::ShowingResult)?;
    let before = engine.snapshot();
    let result = engine.round_view()?.ok_or("view")?.result;
    let database = engine.into_store();
    database
        .connection
        .execute("DELETE FROM runtime_snapshots WHERE snapshot_number>1", [])?;
    let (engine, report) = SessionEngine::restore(database)?;
    let report = report.ok_or("report")?;
    assert_eq!(report.selected_snapshot, Some(1));
    assert!(report.replayed_transitions >= 6);
    assert_eq!(engine.snapshot(), before);
    assert_eq!(engine.round_view()?.ok_or("view")?.result, result);
    Ok(())
}

#[test]
fn periodic_checkpoint_keeps_registry_updates_without_raw_answer_text() -> TestResult {
    let database = LocalDatabase::in_memory()?;
    seed_pack(&database)?;
    let mut engine = at(database, RoundState::Idle)?;
    engine.record_participant(&participant()?)?;
    let mut schedule = CheckpointSchedule::new(DurationMs::new(5000)?)?;
    assert!(schedule.poll(&mut engine, clock(0)?)?);
    assert!(!schedule.poll(&mut engine, clock(4999)?)?);
    assert!(schedule.poll(&mut engine, clock(5000)?)?);
    assert!(schedule.poll(&mut engine, clock(4999)?).is_err());
    let mut foreign = clock(6000)?;
    foreign.epoch = ClockEpochId::new("epoch-2")?;
    assert!(schedule.poll(&mut engine, foreign).is_err());
    let database = engine.into_store();
    assert_eq!(count(&database, "runtime_snapshots")?, 2);
    let (engine, _) = SessionEngine::restore(database)?;
    assert_eq!(
        engine
            .snapshot()
            .ok_or("snapshot")?
            .leaderboard()
            .participants
            .len(),
        1
    );
    assert!(CheckpointSchedule::new(DurationMs::new(0)?).is_err());
    assert!(CheckpointSchedule::new(DurationMs::new(60001)?).is_err());
    Ok(())
}

#[test]
fn restore_paused_or_empty_session_requires_no_round_decision() -> TestResult {
    let (engine, report) = SessionEngine::restore(LocalDatabase::in_memory()?)?;
    assert!(engine.snapshot().is_none());
    assert!(report.is_none());
    let database = LocalDatabase::in_memory()?;
    seed_pack(&database)?;
    let mut engine = at(database, RoundState::Idle)?;
    engine.execute(
        super::sessions::change("pause", "session-1", SessionTransition::Pause)?,
        time()?,
    )?;
    let (mut engine, _) = SessionEngine::restore(engine.into_store())?;
    assert_eq!(
        engine.snapshot().ok_or("snapshot")?.state(),
        SessionState::Paused
    );
    assert!(
        engine
            .continue_recovered(CommandId::new("continue")?)?
            .is_none()
    );
    Ok(())
}
