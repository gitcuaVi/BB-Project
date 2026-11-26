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
fn replay(id: &str) -> TestResult<RoundCommand> {
    Ok(RoundCommand::ReplayVoice {
        command_id: CommandId::new(id)?,
        session_id: SessionId::new("session-1")?,
        round_id: RoundId::new("round-1")?,
    })
}
fn scored() -> TestResult<SessionEngine<MemoryStore>> {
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
    engine.poll_round(clock(13001)?)?;
    Ok(engine)
}

#[test]
fn replay_after_every_terminal_status_keeps_result_and_rejects_stale_callbacks() -> TestResult {
    for status in [
        VoiceCompletion::Completed,
        VoiceCompletion::Failed,
        VoiceCompletion::Cancelled,
        VoiceCompletion::TimedOut,
    ] {
        let mut engine = scored()?;
        let timing = RoundTiming::standard()?;
        let root = RoundId::new("round-1")?;
        assert!(matches!(
            engine.execute_round(replay("too-early")?, clock(13002)?, timing),
            Err(EngineError::Round(RoundError::InvalidState))
        ));
        if status == VoiceCompletion::TimedOut {
            engine.poll_round(clock(28001)?)?;
        } else {
            engine.finish_round_voice(&root, status, clock(13002)?)?;
        }
        let before = engine.round_view()?.ok_or("round")?;
        let board = engine.snapshot().ok_or("session")?.leaderboard().clone();
        let accepted = engine.execute_round_checked(
            replay("replay-1")?,
            Some(RoundState::ShowingResult),
            clock(28002)?,
            timing,
        )?;
        assert_eq!(accepted.event.kind(), RoundEventKind::VoiceReplayed);
        assert_eq!(
            accepted.event.checkpoint().voice_job_id(),
            Some(&RoundId::new("replay-1")?)
        );
        assert_eq!(engine.round_view()?.ok_or("round")?.result, before.result);
        assert_eq!(engine.snapshot().ok_or("session")?.leaderboard(), &board);
        assert!(
            engine
                .finish_round_voice(&root, VoiceCompletion::Completed, clock(28003)?)?
                .is_none()
        );
        assert!(engine.poll_round(clock(43001)?)?.is_none());
        let duplicate = engine.execute_round_checked(
            replay("replay-1")?,
            Some(RoundState::ShowingResult),
            clock(30000)?,
            timing,
        )?;
        assert!(duplicate.was_replayed);
        assert_eq!(duplicate.event, accepted.event);
        assert!(matches!(
            engine.execute_round(replay("replay-1")?, clock(30000)?, timing),
            Err(EngineError::Round(RoundError::CommandConflict))
        ));
        engine.poll_round(clock(43002)?)?.ok_or("replay timeout")?;
        assert_eq!(
            engine.round_view()?.ok_or("round")?.round_state,
            RoundState::ShowingResult
        );
        engine.execute_round(replay("replay-2")?, clock(43003)?, timing)?;
        assert!(
            engine
                .finish_round_voice(
                    &RoundId::new("replay-1")?,
                    VoiceCompletion::Completed,
                    clock(43004)?
                )?
                .is_none()
        );
        engine
            .finish_round_voice(
                &RoundId::new("replay-2")?,
                VoiceCompletion::Completed,
                clock(43004)?,
            )?
            .ok_or("completed")?;
        assert_eq!(engine.snapshot().ok_or("session")?.leaderboard(), &board);
    }
    Ok(())
}

#[test]
fn legacy_checkpoint_roundtrips_and_replay_validates_clock_identity_and_deadline() -> TestResult {
    let mut engine = scored()?;
    let terminal = engine
        .finish_round_voice(
            &RoundId::new("round-1")?,
            VoiceCompletion::Completed,
            clock(13002)?,
        )?
        .ok_or("terminal")?;
    let legacy = serde_json::to_value(terminal.event.checkpoint())?;
    assert!(legacy.get("replay_voice_job_id").is_none());
    let decoded: RoundCheckpoint = serde_json::from_value(legacy.clone())?;
    assert_eq!(serde_json::to_value(decoded)?, legacy);
    let fresh = RoundClock {
        epoch: ClockEpochId::new("epoch-2")?,
        now: MonotonicMs::new(1)?,
    };
    let accepted = engine.execute_round(
        replay("replay-new-epoch")?,
        fresh.clone(),
        RoundTiming::standard()?,
    )?;
    accepted
        .event
        .validate_after(Some(terminal.event.checkpoint()))?;
    for (field, value) in [
        ("replay_voice_job_id", serde_json::json!("wrong-id")),
        ("voice_deadline", serde_json::json!(15000)),
    ] {
        let mut forged = serde_json::to_value(&accepted.event)?;
        forged["checkpoint"][field] = value;
        let forged: RoundEvent = serde_json::from_value(forged)?;
        assert!(
            forged
                .validate_after(Some(terminal.event.checkpoint()))
                .is_err()
        );
    }
    assert!(
        engine
            .poll_round(RoundClock {
                now: MonotonicMs::new(15000)?,
                ..fresh.clone()
            })?
            .is_none()
    );
    assert!(
        engine
            .poll_round(RoundClock {
                now: MonotonicMs::new(15001)?,
                ..fresh
            })?
            .is_some()
    );
    Ok(())
}
