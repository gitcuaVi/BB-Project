mod concurrency;
mod durability;
mod integrity;
use super::{
    TestResult,
    sessions::{abort, change, count, seed_pack, start, time},
};
use crate::LocalDatabase;
use live_quiz_domain::{
    AnswerEvent, AnswerText, DisplayName, DurationMs, EventId, MonotonicMs, Participant,
    ParticipantKey, Platform, RoundId, RoundState, SessionId, UserId, ids::ClockEpochId,
};
use live_quiz_game_engine::{rounds::*, *};

fn clock(ms: u64) -> Result<RoundClock, live_quiz_domain::ValidationError> {
    Ok(RoundClock {
        epoch: ClockEpochId::new("epoch-1")?,
        now: MonotonicMs::new(ms)?,
    })
}
fn timing() -> Result<RoundTiming, RoundError> {
    RoundTiming::new(DurationMs::new(3000)?, DurationMs::new(15000)?)
}
fn prepare(id: &str) -> Result<RoundCommand, live_quiz_domain::ValidationError> {
    Ok(RoundCommand::Prepare {
        command_id: CommandId::new(id)?,
        session_id: SessionId::new("session-1")?,
        question_id: None,
    })
}
fn target(id: &str, action: &str) -> Result<RoundCommand, live_quiz_domain::ValidationError> {
    let command_id = CommandId::new(id)?;
    let session_id = SessionId::new("session-1")?;
    let round_id = RoundId::new("round-1")?;
    Ok(match action {
        "start" => RoundCommand::Start {
            command_id,
            session_id,
            round_id,
        },
        "close" => RoundCommand::Close {
            command_id,
            session_id,
            round_id,
        },
        _ => RoundCommand::Skip {
            command_id,
            session_id,
            round_id,
        },
    })
}
fn answer() -> Result<AnswerEvent, live_quiz_domain::ValidationError> {
    Ok(AnswerEvent::new(
        EventId::new("answer-1")?,
        RoundId::new("round-1")?,
        Participant::new(
            ParticipantKey {
                platform: Platform::Simulator,
                user_id: UserId::new("viewer")?,
            },
            DisplayName::new("Viewer")?,
            None,
        ),
        AnswerText::new("lighter")?,
        MonotonicMs::new(3000)?,
    ))
}
fn open_round(
    database: LocalDatabase,
) -> Result<SessionEngine<LocalDatabase>, Box<dyn std::error::Error>> {
    let mut engine = SessionEngine::open(database)?;
    engine.execute(start("session-1")?, time()?)?;
    engine.execute_round(prepare("round-1")?, clock(0)?, timing()?)?;
    engine.execute_round(target("start", "start")?, clock(0)?, timing()?)?;
    engine.poll_round(clock(3000)?)?;
    Ok(engine)
}
fn close(engine: &mut SessionEngine<LocalDatabase>) -> TestResult {
    engine.poll_round(clock(13001)?)?;
    Ok(())
}
fn score(engine: &mut SessionEngine<LocalDatabase>) -> TestResult {
    close(engine)?;
    engine.poll_round(clock(13001)?)?;
    Ok(())
}

#[test]
fn scores_result_voice_and_audit_atomically_and_recovery_matches_live() -> TestResult {
    let database = LocalDatabase::in_memory()?;
    seed_pack(&database)?;
    let mut engine = open_round(database)?;
    engine.admit_answer(answer()?, &clock(0)?.epoch)?;
    score(&mut engine)?;
    let snapshot = engine.snapshot().ok_or("missing session")?;
    assert_eq!(
        snapshot.leaderboard().participants[0].total_score.get(),
        150
    );
    assert_eq!(
        engine.round_view()?.ok_or("missing view")?.round_state,
        RoundState::Announcing
    );
    engine.finish_round_voice(
        &RoundId::new("round-1")?,
        VoiceCompletion::Completed,
        clock(13002)?,
    )?;
    engine.execute(
        change("pause", "session-1", SessionTransition::Pause)?,
        time()?,
    )?;
    let mut database = engine.into_store();
    assert_eq!(count(&database, "round_audit")?, 6);
    assert_eq!(count(&database, "round_results")?, 1);
    assert_eq!(count(&database, "event_log")?, 1);
    assert_eq!(count(&database, "voice_jobs")?, 1);
    assert_eq!(count(&database, "platform_events")?, 0);
    let recovered = live_quiz_domain::recovery::SessionRecoveryRepository::recover_session(
        &mut database,
        &SessionId::new("session-1")?,
    )?;
    assert_eq!(
        recovered.state.leaderboard().participants[0]
            .total_score
            .get(),
        150
    );
    let mut reopened = SessionEngine::open(database)?;
    assert!(!reopened.needs_round_recovery());
    assert_eq!(
        reopened.snapshot().ok_or("missing session")?.state(),
        SessionState::Paused
    );
    reopened.execute(
        change("resume", "session-1", SessionTransition::Resume)?,
        time()?,
    )?;
    reopened.execute(
        change("complete", "session-1", SessionTransition::Complete)?,
        time()?,
    )?;
    let mut database = reopened.into_store();
    assert_eq!(count(&database, "session_final_snapshots")?, 1);
    assert!(
        database
            .find_session_command(&CommandId::new("complete")?)?
            .is_some()
    );
    Ok(())
}

#[test]
fn skip_has_no_result_or_score_and_consumes_question_number() -> TestResult {
    let database = LocalDatabase::in_memory()?;
    seed_pack(&database)?;
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../../contracts/fixtures/game-pack-content/valid/mixed-question-types.json"
    ))?;
    let q = &fixture["message"]["questions"][1];
    database.connection.execute("INSERT INTO questions(package_id,question_id,position,question_json) VALUES ('package-1',?1,2,?2)",rusqlite::params![q["question_id"].as_str().ok_or("missing id")?,serde_json::to_string(q)?])?;
    let mut engine = open_round(database)?;
    engine.admit_answer(answer()?, &clock(0)?.epoch)?;
    engine.execute_round(target("skip", "skip")?, clock(3000)?, timing()?)?;
    engine.execute_round(prepare("round-2")?, clock(4000)?, timing()?)?;
    let view = engine.round_view()?.ok_or("missing view")?;
    assert_eq!(view.round_number, 2);
    assert_ne!(view.question.question_id.as_str(), "question-1");
    let database = engine.into_store();
    assert_eq!(count(&database, "round_results")?, 0);
    assert_eq!(count(&database, "event_log")?, 0);
    assert_eq!(count(&database, "voice_jobs")?, 0);
    Ok(())
}

#[test]
fn restart_unfinished_requires_safe_skip_and_new_epoch_cannot_resume_old_deadline() -> TestResult {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("restart-round.sqlite");
    {
        let database = LocalDatabase::open(&path)?;
        seed_pack(&database)?;
        let mut engine = open_round(database)?;
        engine.admit_answer(answer()?, &clock(0)?.epoch)?;
    }
    let mut engine = SessionEngine::open(LocalDatabase::open(&path)?)?;
    assert!(engine.needs_round_recovery());
    assert!(engine.poll_round(clock(13001)?).is_err());
    let mut new_epoch = clock(0)?;
    new_epoch.epoch = ClockEpochId::new("epoch-2")?;
    engine.execute_round(target("skip", "skip")?, new_epoch, timing()?)?;
    assert!(!engine.needs_round_recovery());
    let database = engine.into_store();
    assert_eq!(count(&database, "round_results")?, 0);
    Ok(())
}

#[test]
fn abort_from_unsettled_or_announcing_stops_round_in_same_transaction() -> TestResult {
    for scored in [false, true] {
        let database = LocalDatabase::in_memory()?;
        seed_pack(&database)?;
        let mut engine = open_round(database)?;
        engine.admit_answer(answer()?, &clock(0)?.epoch)?;
        if scored {
            score(&mut engine)?;
        }
        let outcome = engine.execute(abort("session-1")?, time()?)?;
        assert_eq!(outcome.event.snapshot().state(), SessionState::Aborted);
        assert!(outcome.event.round_stop().is_some());
        let mut database = engine.into_store();
        assert_eq!(count(&database, "round_results")?, i64::from(scored));
        assert_eq!(count(&database, "session_final_snapshots")?, 1);
        assert!(
            database
                .find_session_command(&CommandId::new("abort")?)?
                .is_some()
        );
        if scored {
            let status: String =
                database
                    .connection
                    .query_row("SELECT status FROM voice_jobs", [], |row| row.get(0))?;
            assert_eq!(status, "cancelled");
        }
    }
    Ok(())
}

#[test]
fn voice_timeout_and_late_duplicate_callback_never_change_settlement() -> TestResult {
    let database = LocalDatabase::in_memory()?;
    seed_pack(&database)?;
    let mut engine = open_round(database)?;
    engine.admit_answer(answer()?, &clock(0)?.epoch)?;
    score(&mut engine)?;
    let result = engine.round_view()?.ok_or("missing view")?.result;
    engine.poll_round(clock(28001)?)?;
    assert!(
        engine
            .finish_round_voice(
                &RoundId::new("round-1")?,
                VoiceCompletion::Completed,
                clock(30000)?
            )?
            .is_none()
    );
    assert_eq!(engine.round_view()?.ok_or("missing view")?.result, result);
    let database = engine.into_store();
    let status: String =
        database
            .connection
            .query_row("SELECT status FROM voice_jobs", [], |row| row.get(0))?;
    assert_eq!(status, "timed_out");
    assert_eq!(count(&database, "event_log")?, 1);
    Ok(())
}

#[test]
fn retry_does_not_duplicate_transitions_or_clear_in_memory_answers() -> TestResult {
    let database = LocalDatabase::in_memory()?;
    seed_pack(&database)?;
    let mut engine = open_round(database)?;
    engine.admit_answer(answer()?, &clock(0)?.epoch)?;
    assert!(
        engine
            .execute_round(target("start", "start")?, clock(9999)?, timing()?)?
            .was_replayed
    );
    assert!(engine.execute(start("session-1")?, time()?)?.was_replayed);
    score(&mut engine)?;
    assert_eq!(
        engine
            .round_view()?
            .ok_or("missing view")?
            .result
            .ok_or("missing result")?
            .winner()
            .ok_or("missing winner")?
            .round_score()
            .get(),
        150
    );
    assert_eq!(count(&engine.into_store(), "round_audit")?, 5);
    Ok(())
}
