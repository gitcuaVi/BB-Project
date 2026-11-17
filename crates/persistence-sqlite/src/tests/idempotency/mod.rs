mod durability;
use super::sessions::{abort, change, count, seed_pack, start, time};
use crate::{LocalDatabase, PersistenceError};
use live_quiz_domain::{
    EventId, MonotonicMs, Platform, RoundId, RoundState, SessionId, ids::ClockEpochId,
};
use live_quiz_game_engine::{idempotency::*, ingestion::*, rounds::*, *};
use serde_json::json;
type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

fn clock(ms: u64) -> TestResult<RoundClock> {
    Ok(RoundClock {
        epoch: ClockEpochId::new("epoch-1")?,
        now: MonotonicMs::new(ms)?,
    })
}
fn prepare() -> TestResult<RoundCommand> {
    Ok(RoundCommand::Prepare {
        command_id: CommandId::new("round-1")?,
        session_id: SessionId::new("session-1")?,
        question_id: None,
    })
}
fn opened(database: LocalDatabase) -> TestResult<SessionEngine<LocalDatabase>> {
    let mut engine = SessionEngine::open(database)?;
    engine.execute(start("session-1")?, time()?)?;
    engine.execute_round(prepare()?, clock(0)?, RoundTiming::standard()?)?;
    engine.execute_round(
        RoundCommand::Start {
            command_id: CommandId::new("round-start")?,
            session_id: SessionId::new("session-1")?,
            round_id: RoundId::new("round-1")?,
        },
        clock(0)?,
        RoundTiming::standard()?,
    )?;
    engine.poll_round(clock(3000)?)?;
    Ok(engine)
}
fn queue(session: &str) -> TestResult<EventIngestion> {
    // Infer connector types through serde; adapter does not add a direct Connector Core dependency.
    Ok(EventIngestion::new(
        IngressBinding {
            session_id: SessionId::new(session)?,
            platform: Platform::Simulator,
            room_id: serde_json::from_value(json!("room-1"))?,
            epoch: clock(0)?.epoch,
        },
        4,
        4,
    )?)
}
fn enqueue(
    queue: &mut EventIngestion,
    engine: &SessionEngine<LocalDatabase>,
    ms: u64,
    text: &str,
) -> TestResult {
    let event = json!({"schema_version":1,"event_id":"event-1","platform":"simulator","room_id":"room-1",
        "event_type":"comment","user":{"platform_user_id":"viewer","display_name":"Viewer"},"content":{"text":text},
        "occurred_at":"2026-11-16T00:00:00Z","local_received_at_monotonic_ms":1});
    assert_eq!(
        queue.enqueue_json(
            engine,
            &serde_json::to_vec(&event)?,
            IngressStamp {
                clock: clock(ms)?,
                occurred_at: serde_json::from_value(json!("2026-11-16T00:00:00Z"))?,
            }
        ),
        EnqueueOutcome::Queued
    );
    Ok(())
}
fn claim(snapshot: &SessionSnapshot) -> TestResult<PlatformEventClaim> {
    Ok(PlatformEventClaim {
        session_id: snapshot.session_id().clone(),
        session_revision: snapshot.revision(),
        round_sequence: snapshot.round_sequence(),
        platform: Platform::Simulator,
        event_id: EventId::new("event-1")?,
        event_type: serde_json::from_value(json!("comment"))?,
        epoch: clock(0)?.epoch,
        received_at: MonotonicMs::new(3000)?,
    })
}

#[test]
fn reconnect_with_new_receipt_time_or_changed_payload_never_scores_twice() -> TestResult {
    let database = LocalDatabase::in_memory()?;
    seed_pack(&database)?;
    let mut engine = opened(database)?;
    let mut queue = queue("session-1")?;
    enqueue(&mut queue, &engine, 3000, "lighter")?;
    assert_eq!(
        queue.process_next(&mut engine)?,
        Some(RoutedEvent::AnswerBuffered)
    );
    enqueue(&mut queue, &engine, 5000, "private-changed-text")?;
    assert_eq!(
        queue.process_next(&mut engine)?,
        Some(RoutedEvent::DuplicateEvent)
    );
    engine.poll_round(clock(13001)?)?;
    engine.poll_round(clock(13001)?)?;
    let board = engine.snapshot().ok_or("snapshot")?;
    assert_eq!(board.leaderboard().participants[0].total_score.get(), 150);
    let database = engine.into_store();
    assert_eq!(count(&database, "platform_events")?, 1);
    assert_eq!(
        database.connection.query_row(
            "SELECT received_monotonic_ms FROM platform_events",
            [],
            |r| r.get::<_, i64>(0)
        )?,
        3000
    );
    assert!(database.connection.query_row(
        "SELECT platform_user_id IS NULL FROM platform_events",
        [],
        |r| r.get::<_, bool>(0)
    )?);
    Ok(())
}

#[test]
fn event_identity_survives_restart_round_skip_and_new_session() -> TestResult {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("dedup.sqlite");
    let database = LocalDatabase::open(&path)?;
    seed_pack(&database)?;
    let mut engine = opened(database)?;
    let mut ingress = queue("session-1")?;
    enqueue(&mut ingress, &engine, 3000, "lighter")?;
    ingress.process_next(&mut engine)?;
    drop(engine);
    let mut engine = SessionEngine::open(LocalDatabase::open(&path)?)?;
    assert!(engine.needs_round_recovery());
    engine.execute_round(
        RoundCommand::Skip {
            command_id: CommandId::new("skip")?,
            session_id: SessionId::new("session-1")?,
            round_id: RoundId::new("round-1")?,
        },
        clock(0)?,
        RoundTiming::standard()?,
    )?;
    let mut ingress = queue("session-1")?;
    enqueue(&mut ingress, &engine, 6000, "lighter")?;
    assert_eq!(
        ingress.process_next(&mut engine)?,
        Some(RoutedEvent::DuplicateEvent)
    );
    engine.execute(abort("session-1")?, time()?)?;
    engine.execute(start("session-2")?, time()?)?;
    let mut ingress = queue("session-2")?;
    enqueue(&mut ingress, &engine, 7000, "lighter")?;
    assert_eq!(
        ingress.process_next(&mut engine)?,
        Some(RoutedEvent::DuplicateEvent)
    );
    assert_eq!(
        engine
            .snapshot()
            .ok_or("snapshot")?
            .leaderboard()
            .participants
            .len(),
        0
    );
    Ok(())
}

#[test]
fn claim_failure_retains_queue_and_buffer_for_retry() -> TestResult {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("failure.sqlite");
    let database = LocalDatabase::open(&path)?;
    seed_pack(&database)?;
    let mut engine = opened(database)?;
    let observer = LocalDatabase::open(&path)?;
    observer.connection.execute_batch("CREATE TRIGGER reject_claim BEFORE INSERT ON platform_events BEGIN SELECT RAISE(ABORT,'injected'); END;")?;
    let mut ingress = queue("session-1")?;
    enqueue(&mut ingress, &engine, 3000, "lighter")?;
    assert!(matches!(
        ingress.process_next(&mut engine),
        Err(EngineError::Store(_))
    ));
    assert_eq!(ingress.queued_len(), 1);
    assert_eq!(ingress.metrics().accepted_total, 0);
    assert_eq!(engine.round_view()?.ok_or("view")?.buffered_answers, 0);
    assert_eq!(count(&observer, "platform_events")?, 0);
    observer
        .connection
        .execute_batch("DROP TRIGGER reject_claim")?;
    assert_eq!(
        ingress.process_next(&mut engine)?,
        Some(RoutedEvent::AnswerBuffered)
    );
    assert_eq!(count(&observer, "platform_events")?, 1);
    Ok(())
}

#[test]
fn platform_keys_are_independent_and_stale_owner_cannot_claim() -> TestResult {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("owner.sqlite");
    let database = LocalDatabase::open(&path)?;
    seed_pack(&database)?;
    let mut engine = SessionEngine::open(database)?;
    engine.execute(start("session-1")?, time()?)?;
    let stale = claim(&engine.snapshot().ok_or("snapshot")?)?;
    let mut writer = LocalDatabase::open(&path)?;
    assert_eq!(
        writer.claim_platform_event(&stale)?,
        EventClaimOutcome::Claimed
    );
    let mut youtube = stale.clone();
    youtube.platform = Platform::Youtube;
    assert_eq!(
        writer.claim_platform_event(&youtube)?,
        EventClaimOutcome::Claimed
    );
    engine.execute(
        change("pause", "session-1", SessionTransition::Pause)?,
        time()?,
    )?;
    let mut old = stale;
    old.event_id = EventId::new("new-stale-id")?;
    assert!(matches!(
        writer.claim_platform_event(&old),
        Err(PersistenceError::SessionConflict)
    ));
    assert_eq!(count(&writer, "platform_events")?, 2);
    Ok(())
}

#[test]
fn guarded_command_retry_returns_original_receipt_without_rechecking_new_state() -> TestResult {
    let database = LocalDatabase::in_memory()?;
    seed_pack(&database)?;
    let mut engine = SessionEngine::open(database)?;
    engine.execute(start("session-1")?, time()?)?;
    assert!(matches!(
        engine.execute_round_checked(
            prepare()?,
            Some(RoundState::Countdown),
            clock(0)?,
            RoundTiming::standard()?
        ),
        Err(EngineError::Round(RoundError::ExpectedStateMismatch))
    ));
    let first = engine.execute_round_checked(
        prepare()?,
        Some(RoundState::Idle),
        clock(0)?,
        RoundTiming::standard()?,
    )?;
    let replay = engine.execute_round_checked(
        prepare()?,
        Some(RoundState::Idle),
        clock(9000)?,
        RoundTiming::standard()?,
    )?;
    assert!(replay.was_replayed);
    assert_eq!(first.event, replay.event);
    assert!(matches!(
        engine.execute_round(prepare()?, clock(0)?, RoundTiming::standard()?),
        Err(EngineError::Round(RoundError::CommandConflict))
    ));
    assert!(matches!(
        engine.registered_command(&CommandId::new("round-1")?)?,
        Some(CommandReceipt::Round(_))
    ));
    let mut engine = SessionEngine::open(engine.into_store())?;
    assert!(
        engine
            .execute_round_checked(
                prepare()?,
                Some(RoundState::Idle),
                clock(9000)?,
                RoundTiming::standard()?
            )?
            .was_replayed
    );
    assert!(matches!(
        engine.registered_command(&CommandId::new("session-1")?)?,
        Some(CommandReceipt::Session(_))
    ));
    Ok(())
}

#[test]
fn expected_session_state_and_global_command_namespace_are_enforced() -> TestResult {
    let database = LocalDatabase::in_memory()?;
    seed_pack(&database)?;
    let mut engine = SessionEngine::open(database)?;
    engine.execute(start("session-1")?, time()?)?;
    let wrong = SessionCommand::Transition {
        command_id: CommandId::new("pause")?,
        session_id: SessionId::new("session-1")?,
        expected_state: Some(SessionState::Paused),
        transition: SessionTransition::Pause,
    };
    assert!(matches!(
        engine.execute(wrong, time()?),
        Err(EngineError::Session(SessionError::ExpectedStateMismatch))
    ));
    let pause = SessionCommand::Transition {
        command_id: CommandId::new("pause")?,
        session_id: SessionId::new("session-1")?,
        expected_state: Some(SessionState::Active),
        transition: SessionTransition::Pause,
    };
    let original = engine.execute(pause.clone(), time()?)?;
    assert!(engine.execute(pause.clone(), time()?)?.was_replayed);
    engine.execute(
        change("resume", "session-1", SessionTransition::Resume)?,
        time()?,
    )?;
    let retry_after_resume = engine.execute(pause, time()?)?;
    assert!(retry_after_resume.was_replayed);
    assert_eq!(retry_after_resume.event, original.event);
    assert_eq!(
        engine.snapshot().ok_or("snapshot")?.state(),
        SessionState::Active
    );
    let collision = RoundCommand::Prepare {
        command_id: CommandId::new("pause")?,
        session_id: SessionId::new("session-1")?,
        question_id: None,
    };
    assert!(
        engine
            .execute_round(collision, clock(0)?, RoundTiming::standard()?)
            .is_err()
    );
    engine.execute_round(prepare()?, clock(0)?, RoundTiming::standard()?)?;
    assert!(
        engine
            .execute(
                change(
                    "round-1",
                    "session-1",
                    SessionTransition::Abort {
                        reason_code: AbortReason::OperatorRequested
                    }
                )?,
                time()?
            )
            .is_err()
    );
    assert_eq!(
        engine.snapshot().ok_or("snapshot")?.state(),
        SessionState::Active
    );
    Ok(())
}
