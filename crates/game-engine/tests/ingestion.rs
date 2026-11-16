#[path = "ingestion/contracts.rs"]
mod contracts;
mod support;
#[path = "ingestion/worker.rs"]
mod worker;
use live_quiz_connector_core::{ConnectorHealth, RoomId, UtcTimestamp};
use live_quiz_domain::{MonotonicMs, Platform, RoundId, SessionId, ids::ClockEpochId};
use live_quiz_game_engine::{ingestion::*, rounds::*, *};
use serde_json::{Value, json};
use support::*;

fn clock(ms: u64) -> TestResult<RoundClock> {
    Ok(RoundClock {
        epoch: ClockEpochId::new("epoch-1")?,
        now: MonotonicMs::new(ms)?,
    })
}
fn stamp(ms: u64) -> TestResult<IngressStamp> {
    Ok(IngressStamp {
        clock: clock(ms)?,
        occurred_at: UtcTimestamp::parse("2026-11-16T00:00:00Z")?,
    })
}
fn engine() -> TestResult<SessionEngine<MemoryStore>> {
    let mut engine = countdown(MemoryStore::new()?)?;
    engine.poll_round(clock(3000)?)?;
    Ok(engine)
}
fn countdown(store: MemoryStore) -> TestResult<SessionEngine<MemoryStore>> {
    let mut engine = SessionEngine::open(store)?;
    engine.execute(start("session-1")?, time()?)?;
    engine.execute_round(
        RoundCommand::Prepare {
            command_id: CommandId::new("round-1")?,
            session_id: SessionId::new("session-1")?,
            question_id: None,
        },
        clock(0)?,
        RoundTiming::standard()?,
    )?;
    engine.execute_round(
        RoundCommand::Start {
            command_id: CommandId::new("start-round")?,
            session_id: SessionId::new("session-1")?,
            round_id: RoundId::new("round-1")?,
        },
        clock(0)?,
        RoundTiming::standard()?,
    )?;
    Ok(engine)
}
fn ingress(capacity: usize) -> TestResult<EventIngestion> {
    Ok(EventIngestion::new(
        IngressBinding {
            session_id: SessionId::new("session-1")?,
            platform: Platform::Simulator,
            room_id: RoomId::new("room-1")?,
            epoch: ClockEpochId::new("epoch-1")?,
        },
        capacity,
        2,
    )?)
}
fn comment(id: &str, user: &str) -> Value {
    json!({"schema_version":1,"event_id":id,"platform":"simulator","room_id":"room-1",
        "event_type":"comment","user":{"platform_user_id":user,"display_name":"Viewer"},
        "content":{"text":"lighter"},"occurred_at":"2026-11-16T00:00:00Z",
        "local_received_at_monotonic_ms":0})
}
fn enqueue(
    queue: &mut EventIngestion,
    engine: &SessionEngine<MemoryStore>,
    event: &Value,
    ms: u64,
) -> TestResult<EnqueueOutcome> {
    Ok(queue.enqueue_json(engine, &serde_json::to_vec(event)?, stamp(ms)?))
}

#[test]
fn stamps_before_queue_and_scores_by_local_receipt_not_payload_or_processing_time() -> TestResult {
    let mut engine = engine()?;
    let mut queue = ingress(4)?;
    let mut later = comment("second", "second-user");
    later["local_received_at_monotonic_ms"] = json!(3000);
    later["platform_created_at"] = json!("2020-01-01T00:00:00Z");
    assert_eq!(
        enqueue(&mut queue, &engine, &comment("first", "first-user"), 3000)?,
        EnqueueOutcome::Queued
    );
    assert_eq!(
        enqueue(&mut queue, &engine, &later, 5000)?,
        EnqueueOutcome::Queued
    );
    // Simulate waiting on the worker; dispatch must retain stamps, then poll at the later clock.
    assert_eq!(
        queue.process_next(&mut engine),
        Some(RoutedEvent::AnswerBuffered)
    );
    assert_eq!(
        queue.process_next(&mut engine),
        Some(RoutedEvent::AnswerBuffered)
    );
    engine.poll_round(clock(13001)?)?;
    engine.poll_round(clock(13001)?)?;
    let board = engine.snapshot().ok_or("snapshot")?;
    let scores: Vec<_> = board
        .leaderboard()
        .participants
        .iter()
        .map(|p| p.total_score.get())
        .collect();
    assert_eq!(scores, vec![150, 140]);
    assert_eq!(queue.metrics().accepted_total, 2);
    Ok(())
}

#[test]
fn inclusive_window_and_closed_round_reject_delayed_answers() -> TestResult {
    let mut engine = engine()?;
    let mut queue = ingress(4)?;
    for (id, ms) in [
        ("early", 2999),
        ("open", 3000),
        ("end", 13000),
        ("late", 13001),
    ] {
        enqueue(&mut queue, &engine, &comment(id, id), ms)?;
    }
    assert_eq!(
        queue.process_next(&mut engine),
        Some(RoutedEvent::Rejected(IngressRejection::OutsideWindow))
    );
    assert_eq!(
        queue.process_next(&mut engine),
        Some(RoutedEvent::AnswerBuffered)
    );
    assert_eq!(
        queue.process_next(&mut engine),
        Some(RoutedEvent::AnswerBuffered)
    );
    assert_eq!(
        queue.process_next(&mut engine),
        Some(RoutedEvent::Rejected(IngressRejection::OutsideWindow))
    );
    enqueue(
        &mut queue,
        &engine,
        &comment("already-closed", "user"),
        13001,
    )?;
    engine.poll_round(clock(13001)?)?;
    assert_eq!(
        queue.process_next(&mut engine),
        Some(RoutedEvent::Rejected(IngressRejection::OutsideWindow))
    );
    Ok(())
}

#[test]
fn burst_is_bounded_drop_newest_and_can_retry_original_stamp() -> TestResult {
    let mut engine = engine()?;
    let mut queue = ingress(2)?;
    let event = comment("one", "user");
    for index in 0..10000 {
        let expected = if index < 2 {
            EnqueueOutcome::Queued
        } else {
            EnqueueOutcome::Backpressure
        };
        assert_eq!(enqueue(&mut queue, &engine, &event, 3000)?, expected);
    }
    assert_eq!(queue.queued_len(), 2);
    assert_eq!(queue.metrics().high_watermark, 2);
    assert_eq!(queue.metrics().dropped_total, 9998);
    queue.process_next(&mut engine);
    assert_eq!(
        enqueue(&mut queue, &engine, &event, 3000)?,
        EnqueueOutcome::Queued
    );
    assert_eq!(
        queue.process_next(&mut engine),
        Some(RoutedEvent::DuplicateAnswer)
    );
    assert_eq!(
        queue.process_next(&mut engine),
        Some(RoutedEvent::DuplicateAnswer)
    );
    assert_eq!(queue.metrics().duplicate_total, 2);
    Ok(())
}

#[test]
fn quarantine_and_debug_never_retain_raw_payloads_and_bad_events_do_not_crash_session() -> TestResult
{
    let mut engine = engine()?;
    let mut queue = ingress(4)?;
    for _ in 0..1000 {
        assert_eq!(
            queue.enqueue_json(&engine, b"private-token-and-raw-chat", stamp(3000)?),
            EnqueueOutcome::Rejected(IngressRejection::InvalidEvent)
        );
    }
    let mut secret = comment("secret-id", "private-user");
    secret["content"]["text"] = json!("private-chat");
    secret["extensions"] = json!({"token":"private-token"});
    enqueue(&mut queue, &engine, &secret, 3000)?;
    let debug = format!("{queue:?}");
    for private in ["private-chat", "private-token", "private-user", "secret-id"] {
        assert!(!debug.contains(private));
    }
    assert_eq!(queue.metrics().quarantine_evicted_total, 998);
    assert_eq!(
        queue.take_quarantined(),
        Some(IngressRejection::InvalidEvent)
    );
    assert_eq!(
        queue.take_quarantined(),
        Some(IngressRejection::InvalidEvent)
    );
    assert_eq!(queue.take_quarantined(), None);
    assert_eq!(
        queue.process_next(&mut engine),
        Some(RoutedEvent::AnswerBuffered)
    );
    assert_eq!(
        engine.snapshot().ok_or("snapshot")?.state(),
        SessionState::Active
    );
    Ok(())
}

#[test]
fn capacity_size_source_epoch_and_clock_are_guarded() -> TestResult {
    let engine = engine()?;
    let mut queue = ingress(2)?;
    assert_eq!(
        queue.enqueue_json(&engine, &vec![b'x'; MAX_EVENT_BYTES + 1], stamp(3000)?),
        EnqueueOutcome::Rejected(IngressRejection::PayloadTooLarge)
    );
    let mut wrong = comment("wrong", "user");
    wrong["room_id"] = json!("another-room");
    assert_eq!(
        enqueue(&mut queue, &engine, &wrong, 3000)?,
        EnqueueOutcome::Rejected(IngressRejection::WrongSource)
    );
    wrong["room_id"] = json!("room-1");
    wrong["platform"] = json!("youtube");
    assert_eq!(
        enqueue(&mut queue, &engine, &wrong, 3000)?,
        EnqueueOutcome::Rejected(IngressRejection::WrongSource)
    );
    enqueue(&mut queue, &engine, &comment("valid", "user"), 5000)?;
    assert_eq!(
        enqueue(&mut queue, &engine, &comment("back", "user"), 4999)?,
        EnqueueOutcome::Rejected(IngressRejection::ClockWentBack)
    );
    let mut other_epoch = stamp(5000)?;
    other_epoch.clock.epoch = ClockEpochId::new("epoch-2")?;
    assert_eq!(
        queue.enqueue_json(
            &engine,
            &serde_json::to_vec(&comment("epoch", "user"))?,
            other_epoch
        ),
        EnqueueOutcome::Rejected(IngressRejection::ClockEpochMismatch)
    );
    for (capacity, quarantine) in [
        (0, 1),
        (MAX_QUEUE_CAPACITY + 1, 1),
        (1, 0),
        (1, MAX_QUARANTINE_CAPACITY + 1),
    ] {
        let binding = IngressBinding {
            session_id: SessionId::new("s")?,
            platform: Platform::Simulator,
            room_id: RoomId::new("r")?,
            epoch: clock(0)?.epoch,
        };
        assert!(matches!(
            EventIngestion::new(binding, capacity, quarantine),
            Err(IngressRejection::InvalidCapacity)
        ));
    }
    Ok(())
}

#[test]
fn stale_round_and_new_session_cannot_receive_old_queued_comments() -> TestResult {
    let mut engine = engine()?;
    let mut queue = ingress(4)?;
    enqueue(&mut queue, &engine, &comment("old-round", "user"), 3000)?;
    engine.execute_round(
        RoundCommand::Skip {
            command_id: CommandId::new("skip")?,
            session_id: SessionId::new("session-1")?,
            round_id: RoundId::new("round-1")?,
        },
        clock(3000)?,
        RoundTiming::standard()?,
    )?;
    engine.execute_round(
        RoundCommand::Prepare {
            command_id: CommandId::new("round-2")?,
            session_id: SessionId::new("session-1")?,
            question_id: None,
        },
        clock(3000)?,
        RoundTiming::standard()?,
    )?;
    assert_eq!(
        queue.process_next(&mut engine),
        Some(RoutedEvent::Rejected(IngressRejection::StaleRound))
    );
    enqueue(&mut queue, &engine, &comment("old-session", "user"), 3000)?;
    engine.execute(
        change(
            "abort",
            "session-1",
            SessionTransition::Abort {
                reason_code: AbortReason::OperatorRequested,
            },
        )?,
        time()?,
    )?;
    engine.execute(start("session-2")?, time()?)?;
    assert_eq!(
        queue.process_next(&mut engine),
        Some(RoutedEvent::Rejected(IngressRejection::WrongSession))
    );
    assert_eq!(
        enqueue(&mut queue, &engine, &comment("new", "user"), 3000)?,
        EnqueueOutcome::Rejected(IngressRejection::WrongSession)
    );
    Ok(())
}

#[test]
fn status_is_informational_while_paused_and_user_events_are_rejected() -> TestResult {
    let mut engine = SessionEngine::open(MemoryStore::new()?)?;
    engine.execute(start("session-1")?, time()?)?;
    let mut queue = ingress(4)?;
    let mut status = comment("status", "user");
    status.as_object_mut().ok_or("object")?.remove("user");
    status["event_type"] = json!("connector_status");
    status["content"] = json!({"status":"reconnecting"});
    enqueue(&mut queue, &engine, &status, 3000)?;
    enqueue(&mut queue, &engine, &comment("comment", "user"), 3000)?;
    engine.execute(
        change("pause", "session-1", SessionTransition::Pause)?,
        time()?,
    )?;
    assert_eq!(
        queue.process_next(&mut engine),
        Some(RoutedEvent::ConnectorStatus {
            health: ConnectorHealth::Reconnecting
        })
    );
    assert_eq!(
        queue.process_next(&mut engine),
        Some(RoutedEvent::Rejected(IngressRejection::NotActive))
    );
    assert_eq!(
        engine.snapshot().ok_or("snapshot")?.state(),
        SessionState::Paused
    );
    Ok(())
}

#[test]
fn replayed_comment_is_noop_and_conflicting_payload_is_quarantined() -> TestResult {
    let mut engine = engine()?;
    let mut queue = ingress(4)?;
    let event = comment("same", "user");
    enqueue(&mut queue, &engine, &event, 3000)?;
    enqueue(&mut queue, &engine, &event, 3000)?;
    let mut changed = event;
    changed["content"]["text"] = json!("changed");
    enqueue(&mut queue, &engine, &changed, 3000)?;
    assert_eq!(
        queue.process_next(&mut engine),
        Some(RoutedEvent::AnswerBuffered)
    );
    assert_eq!(
        queue.process_next(&mut engine),
        Some(RoutedEvent::DuplicateAnswer)
    );
    assert_eq!(
        queue.process_next(&mut engine),
        Some(RoutedEvent::Rejected(IngressRejection::EventConflict))
    );
    assert_eq!(engine.round_view()?.ok_or("view")?.buffered_answers, 1);
    assert_eq!(queue.process_next(&mut engine), None);
    assert_eq!(queue.metrics().queued_total, 3);
    assert_eq!(queue.metrics().accepted_total, 1);
    assert_eq!(queue.metrics().rejected_total, 1);
    Ok(())
}
