mod support;
use live_quiz_domain::{MonotonicMs, RoundId, RoundState, SessionId, ids::ClockEpochId};
use live_quiz_game_engine::{rounds::*, *};
use support::*;

fn clock(ms: u64) -> TestResult<RoundClock> {
    Ok(RoundClock {
        epoch: ClockEpochId::new("epoch-1")?,
        now: MonotonicMs::new(ms)?,
    })
}
fn cancel() -> TestResult<RoundCommand> {
    Ok(RoundCommand::CancelVoice {
        command_id: CommandId::new("cancel")?,
        session_id: SessionId::new("session-1")?,
        round_id: RoundId::new("round-1")?,
    })
}

#[test]
fn cancel_is_guarded_durable_and_preserves_result_at_the_voice_deadline() -> TestResult {
    for (now, expected_status) in [
        (13002, VoiceCompletion::Cancelled),
        (28001, VoiceCompletion::Cancelled),
        (28002, VoiceCompletion::TimedOut),
    ] {
        let mut engine = SessionEngine::open(MemoryStore::new()?)?;
        let timing = RoundTiming::standard()?;
        engine.execute(start("session-1")?, time()?)?;
        engine.execute_round(
            RoundCommand::Prepare {
                command_id: CommandId::new("round-1")?,
                session_id: SessionId::new("session-1")?,
                question_id: None,
            },
            clock(0)?,
            timing,
        )?;
        assert!(matches!(
            engine.execute_round(cancel()?, clock(0)?, timing),
            Err(EngineError::Round(RoundError::InvalidState))
        ));
        engine.execute_round(
            RoundCommand::Start {
                command_id: CommandId::new("start")?,
                session_id: SessionId::new("session-1")?,
                round_id: RoundId::new("round-1")?,
            },
            clock(0)?,
            timing,
        )?;
        engine.poll_round(clock(3000)?)?;
        engine.poll_round(clock(13001)?)?;
        let scored = engine.poll_round(clock(13001)?)?.ok_or("scored")?;
        let before = engine.round_view()?.ok_or("round")?;
        assert!(matches!(
            engine.execute_round_checked(
                cancel()?,
                Some(RoundState::ShowingResult),
                clock(now)?,
                timing
            ),
            Err(EngineError::Round(RoundError::ExpectedStateMismatch))
        ));
        let cancelled = engine.execute_round_checked(
            cancel()?,
            Some(RoundState::Announcing),
            clock(now)?,
            timing,
        )?;
        assert_eq!(cancelled.event.kind(), RoundEventKind::VoiceFinished);
        assert_eq!(
            cancelled.event.checkpoint().voice_status(),
            Some(expected_status)
        );
        assert_eq!(engine.round_view()?.ok_or("round")?.result, before.result);
        cancelled
            .event
            .validate_after(Some(scored.event.checkpoint()))?;
        let journal: RoundEvent = serde_json::from_str(&serde_json::to_string(&cancelled.event)?)?;
        assert_eq!(journal, cancelled.event);
        let retried = engine.execute_round_checked(
            cancel()?,
            Some(RoundState::Announcing),
            clock(now + 100)?,
            timing,
        )?;
        assert!(retried.was_replayed);
        assert_eq!(retried.event, cancelled.event);
        assert!(matches!(
            engine.execute_round_checked(cancel()?, None, clock(now + 100)?, timing),
            Err(EngineError::Round(RoundError::CommandConflict))
        ));
    }
    Ok(())
}
