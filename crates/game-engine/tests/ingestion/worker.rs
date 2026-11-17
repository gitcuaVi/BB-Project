use super::*;
use live_quiz_domain::RoundState;
use std::num::NonZeroU16;

fn budget() -> TestResult<NonZeroU16> {
    NonZeroU16::new(1).ok_or_else(|| "budget".into())
}

#[test]
fn worker_does_not_close_until_every_queued_answer_is_dispatched() -> TestResult {
    let mut engine = engine()?;
    let mut queue = ingress(4)?;
    enqueue(&mut queue, &engine, &comment("one", "one"), 3000)?;
    enqueue(&mut queue, &engine, &comment("two", "two"), 13000)?;
    let first = queue.drain_and_poll(&mut engine, clock(13001)?, budget()?)?;
    assert!(first.has_pending);
    assert!(first.round_transitions.is_empty());
    assert_eq!(
        engine.round_view()?.ok_or("view")?.round_state,
        RoundState::AcceptingAnswers
    );
    let second = queue.drain_and_poll(&mut engine, clock(13001)?, budget()?)?;
    assert!(!second.has_pending);
    assert_eq!(second.events, vec![RoutedEvent::AnswerBuffered]);
    assert_eq!(second.round_transitions.len(), 1);
    let third = queue.drain_and_poll(&mut engine, clock(13001)?, budget()?)?;
    assert_eq!(
        third.round_transitions[0].event.kind(),
        RoundEventKind::RoundScored
    );
    let view = engine.round_view()?.ok_or("view")?;
    assert_eq!(
        view.result
            .ok_or("result")?
            .counts()
            .correct_users_count
            .get(),
        2
    );
    Ok(())
}

#[test]
fn delayed_countdown_opens_before_dispatch_at_original_window() -> TestResult {
    let mut engine = countdown(MemoryStore::new()?)?;
    let mut queue = ingress(4)?;
    enqueue(&mut queue, &engine, &comment("early", "one"), 2999)?;
    enqueue(&mut queue, &engine, &comment("on-time", "two"), 3000)?;
    let first = queue.drain_and_poll(&mut engine, clock(12000)?, budget()?)?;
    assert_eq!(
        first.events,
        vec![RoutedEvent::Rejected(IngressRejection::OutsideWindow)]
    );
    let second = queue.drain_and_poll(&mut engine, clock(12000)?, budget()?)?;
    assert_eq!(second.events, vec![RoutedEvent::AnswerBuffered]);
    assert_eq!(
        second.round_transitions[0].event.kind(),
        RoundEventKind::AnswersOpened
    );
    assert_eq!(engine.round_view()?.ok_or("view")?.buffered_answers, 1);
    Ok(())
}

#[test]
fn pending_countdown_event_survives_store_failure_and_retry() -> TestResult {
    let store = MemoryStore::new()?;
    let failure = store.fail.clone();
    let mut engine = countdown(store)?;
    let mut queue = ingress(2)?;
    enqueue(&mut queue, &engine, &comment("retry", "user"), 3000)?;
    failure.set(true);
    assert!(matches!(
        queue.drain_and_poll(&mut engine, clock(3000)?, budget()?),
        Err(EngineError::Store(_))
    ));
    assert_eq!(queue.queued_len(), 1);
    assert_eq!(
        engine.round_view()?.ok_or("view")?.round_state,
        RoundState::Countdown
    );
    failure.set(false);
    assert_eq!(
        queue
            .drain_and_poll(&mut engine, clock(3000)?, budget()?)?
            .events,
        vec![RoutedEvent::AnswerBuffered]
    );
    assert_eq!(queue.queued_len(), 0);
    Ok(())
}

#[test]
fn recovered_unfinished_round_cannot_ingest_into_empty_buffer() -> TestResult {
    let mut engine = SessionEngine::open(engine()?.into_store())?;
    let mut queue = ingress(2)?;
    enqueue(&mut queue, &engine, &comment("recovery", "user"), 3000)?;
    assert_eq!(
        queue.process_next(&mut engine)?,
        Some(RoutedEvent::Rejected(IngressRejection::RecoveryRequired))
    );
    Ok(())
}

#[test]
fn invalid_worker_clock_cannot_consume_or_advance_queued_events() -> TestResult {
    let mut engine = engine()?;
    let mut queue = ingress(2)?;
    enqueue(&mut queue, &engine, &comment("queued", "user"), 5000)?;
    assert!(matches!(
        queue.drain_and_poll(&mut engine, clock(4999)?, budget()?),
        Err(EngineError::Round(RoundError::ClockWentBack))
    ));
    let mut foreign = clock(5000)?;
    foreign.epoch = ClockEpochId::new("epoch-2")?;
    assert!(matches!(
        queue.drain_and_poll(&mut engine, foreign, budget()?),
        Err(EngineError::Round(RoundError::ClockEpochMismatch))
    ));
    assert_eq!(queue.queued_len(), 1);
    assert_eq!(engine.round_view()?.ok_or("view")?.buffered_answers, 0);
    assert_eq!(
        queue
            .drain_and_poll(&mut engine, clock(5000)?, budget()?)?
            .events,
        vec![RoutedEvent::AnswerBuffered]
    );
    Ok(())
}
