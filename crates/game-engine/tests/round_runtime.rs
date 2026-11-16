mod support;
use live_quiz_domain::{
    AnswerEvent, AnswerText, DurationMs, EventId, MonotonicMs, Platform, RoundId, RoundState,
    SessionId, ids::ClockEpochId,
};
use live_quiz_game_engine::{rounds::*, *};
use support::*;

fn clock(ms: u64) -> TestResult<RoundClock> {
    Ok(RoundClock {
        epoch: ClockEpochId::new("epoch-1")?,
        now: MonotonicMs::new(ms)?,
    })
}
fn timing() -> TestResult<RoundTiming> {
    Ok(RoundTiming::new(
        DurationMs::new(3000)?,
        DurationMs::new(15000)?,
    )?)
}
fn prepare(id: &str) -> TestResult<RoundCommand> {
    Ok(RoundCommand::Prepare {
        command_id: CommandId::new(id)?,
        session_id: SessionId::new("session-1")?,
        question_id: None,
    })
}
fn target(id: &str, action: &str) -> TestResult<RoundCommand> {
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
fn opened() -> TestResult<SessionEngine<MemoryStore>> {
    let mut engine = SessionEngine::open(MemoryStore::new()?)?;
    engine.execute(start("session-1")?, time()?)?;
    engine.execute_round(prepare("round-1")?, clock(0)?, timing()?)?;
    engine.execute_round(target("start", "start")?, clock(0)?, timing()?)?;
    engine.poll_round(clock(3000)?)?;
    Ok(engine)
}
fn answer(id: &str, ms: u64, text: &str) -> TestResult<AnswerEvent> {
    Ok(AnswerEvent::new(
        EventId::new(id)?,
        RoundId::new("round-1")?,
        participant(Platform::Simulator, "Viewer")?,
        AnswerText::new(text)?,
        MonotonicMs::new(ms)?,
    ))
}
fn score(engine: &mut SessionEngine<MemoryStore>) -> TestResult {
    engine.poll_round(clock(13001)?)?;
    engine.poll_round(clock(13001)?)?;
    Ok(())
}

#[test]
fn phases_preserve_inclusive_answer_boundaries_and_auto_close_once() -> TestResult {
    let mut engine = opened()?;
    let epoch = clock(0)?.epoch;
    assert!(
        engine
            .admit_answer(answer("before", 2999, "lighter")?, &epoch)
            .is_err()
    );
    assert_eq!(
        engine.admit_answer(answer("at-open", 3000, "lighter")?, &epoch)?,
        AnswerAdmission::Buffered
    );
    assert_eq!(
        engine.admit_answer(answer("at-open", 3000, "lighter")?, &epoch)?,
        AnswerAdmission::AlreadyBuffered
    );
    assert!(engine.poll_round(clock(13000)?)?.is_none());
    engine.admit_answer(answer("at-close", 13000, "wrong")?, &epoch)?;
    assert!(
        engine
            .admit_answer(answer("after", 13001, "lighter")?, &epoch)
            .is_err()
    );
    let closed = engine.poll_round(clock(13001)?)?.ok_or("did not close")?;
    assert_eq!(closed.event.kind(), RoundEventKind::AnswersClosed);
    assert!(
        engine
            .admit_answer(answer("late", 13000, "lighter")?, &epoch)
            .is_err()
    );
    let scored = engine.poll_round(clock(13001)?)?.ok_or("did not score")?;
    assert_eq!(scored.event.kind(), RoundEventKind::RoundScored);
    assert_eq!(
        engine
            .snapshot()
            .ok_or("missing session")?
            .leaderboard()
            .participants[0]
            .total_score
            .get(),
        150
    );
    assert!(engine.poll_round(clock(13001)?)?.is_none());
    Ok(())
}

#[test]
fn manual_close_uses_original_duration_for_speed_bonus_and_rejects_stale_target() -> TestResult {
    let mut engine = opened()?;
    engine.admit_answer(answer("correct", 5000, "lighter")?, &clock(0)?.epoch)?;
    let mut stale = target("stale", "close")?;
    if let RoundCommand::Close { round_id, .. } = &mut stale {
        *round_id = RoundId::new("old-round")?;
    }
    assert!(
        engine
            .execute_round(stale, clock(5000)?, timing()?)
            .is_err()
    );
    engine.execute_round(target("close", "close")?, clock(5000)?, timing()?)?;
    engine.poll_round(clock(5000)?)?;
    let view = engine.round_view()?.ok_or("missing view")?;
    assert_eq!(view.round_state, RoundState::Announcing);
    assert_eq!(
        view.result
            .ok_or("missing result")?
            .winner()
            .ok_or("missing winner")?
            .round_score()
            .get(),
        140
    );
    Ok(())
}

#[test]
fn skip_from_each_unscored_phase_awards_nothing() -> TestResult {
    for phase in 0..4 {
        let mut engine = SessionEngine::open(MemoryStore::new()?)?;
        engine.execute(start("session-1")?, time()?)?;
        engine.execute_round(prepare("round-1")?, clock(0)?, timing()?)?;
        if phase >= 1 {
            engine.execute_round(target("start", "start")?, clock(0)?, timing()?)?;
        }
        if phase >= 2 {
            engine.poll_round(clock(3000)?)?;
            engine.admit_answer(answer("correct", 3000, "lighter")?, &clock(0)?.epoch)?;
        }
        if phase >= 3 {
            engine.execute_round(target("close", "close")?, clock(3000)?, timing()?)?;
        }
        engine.execute_round(target("skip", "skip")?, clock(3000)?, timing()?)?;
        assert!(engine.round_view()?.is_none());
        assert!(
            engine
                .snapshot()
                .ok_or("missing session")?
                .leaderboard()
                .applied_round_ids
                .is_empty()
        );
        assert!(engine.poll_round(clock(20000)?)?.is_none());
    }
    Ok(())
}

#[test]
fn countdown_poll_delay_never_extends_the_original_window() -> TestResult {
    let mut engine = SessionEngine::open(MemoryStore::new()?)?;
    engine.execute(start("session-1")?, time()?)?;
    engine.execute_round(prepare("round-1")?, clock(0)?, timing()?)?;
    engine.execute_round(target("start", "start")?, clock(0)?, timing()?)?;
    engine.poll_round(clock(20000)?)?;
    assert_eq!(
        engine.round_view()?.ok_or("missing view")?.timer_deadline,
        Some(MonotonicMs::new(13000)?)
    );
    engine.poll_round(clock(20000)?)?;
    engine.poll_round(clock(20000)?)?;
    assert_eq!(
        engine
            .round_view()?
            .ok_or("missing view")?
            .result
            .ok_or("missing result")?
            .counts()
            .accepted_comment_count
            .get(),
        0
    );
    Ok(())
}

#[test]
fn voice_timeout_ack_failure_and_stale_job_do_not_change_result() -> TestResult {
    for status in [
        VoiceCompletion::Completed,
        VoiceCompletion::Failed,
        VoiceCompletion::Cancelled,
        VoiceCompletion::TimedOut,
    ] {
        let mut engine = opened()?;
        score(&mut engine)?;
        let before = engine.round_view()?.ok_or("missing view")?.result;
        assert!(
            engine
                .finish_round_voice(
                    &RoundId::new("old-job")?,
                    VoiceCompletion::Completed,
                    clock(13001)?
                )?
                .is_none()
        );
        if status == VoiceCompletion::TimedOut {
            engine.poll_round(clock(28001)?)?;
        } else {
            engine.finish_round_voice(&RoundId::new("round-1")?, status, clock(13002)?)?;
        }
        assert_eq!(
            engine.round_view()?.ok_or("missing view")?.round_state,
            RoundState::ShowingResult
        );
        assert_eq!(engine.round_view()?.ok_or("missing view")?.result, before);
        assert!(
            engine
                .finish_round_voice(
                    &RoundId::new("round-1")?,
                    VoiceCompletion::Completed,
                    clock(30000)?
                )?
                .is_none()
        );
    }
    Ok(())
}

#[test]
fn restart_of_unfinished_round_cannot_score_empty_buffer_but_can_skip_or_abort() -> TestResult {
    for skipping in [false, true] {
        let mut engine = opened()?;
        engine.admit_answer(answer("correct", 3000, "lighter")?, &clock(0)?.epoch)?;
        let mut engine = SessionEngine::open(engine.into_store())?;
        assert!(engine.needs_round_recovery());
        assert!(engine.round_view().is_err());
        assert!(engine.poll_round(clock(15000)?).is_err());
        if skipping {
            let mut new_clock = clock(1)?;
            new_clock.epoch = ClockEpochId::new("epoch-2")?;
            engine.execute_round(target("skip", "skip")?, new_clock, timing()?)?;
        } else {
            engine.execute(
                change(
                    "abort",
                    "session-1",
                    SessionTransition::Abort {
                        reason_code: AbortReason::RecoveryTerminated,
                    },
                )?,
                time()?,
            )?;
        }
        assert!(!engine.needs_round_recovery());
        assert!(
            engine
                .snapshot()
                .ok_or("missing session")?
                .leaderboard()
                .applied_round_ids
                .is_empty()
        );
    }
    Ok(())
}

#[test]
fn view_redacts_answer_and_raw_chat_and_clock_guard_is_strict() -> TestResult {
    let mut engine = opened()?;
    let value = serde_json::to_value(engine.round_view()?.ok_or("missing view")?)?;
    assert!(value["question"].get("answer").is_none());
    assert!(value["question"].get("explanation").is_none());
    assert!(value["result"].is_null());
    assert!(engine.poll_round(clock(2999)?).is_err());
    let mut foreign = clock(3001)?;
    foreign.epoch = ClockEpochId::new("other")?;
    assert!(engine.poll_round(foreign).is_err());
    engine.admit_answer(
        answer("chat", 3000, "private-chat-marker")?,
        &clock(0)?.epoch,
    )?;
    assert!(!format!("{engine:?}").contains("private-chat-marker"));
    Ok(())
}

#[test]
fn failed_score_persistence_preserves_buffer_and_retry_awards_once() -> TestResult {
    let store = MemoryStore::new()?;
    let fail = store.fail.clone();
    let mut engine = SessionEngine::open(store)?;
    engine.execute(start("session-1")?, time()?)?;
    engine.execute_round(prepare("round-1")?, clock(0)?, timing()?)?;
    engine.execute_round(target("start", "start")?, clock(0)?, timing()?)?;
    engine.poll_round(clock(3000)?)?;
    engine.admit_answer(answer("correct", 3000, "lighter")?, &clock(0)?.epoch)?;
    engine.poll_round(clock(13001)?)?;
    let before = engine.snapshot();
    fail.set(true);
    assert!(engine.poll_round(clock(13001)?).is_err());
    assert_eq!(engine.snapshot(), before);
    fail.set(false);
    engine.poll_round(clock(13001)?)?;
    assert_eq!(
        engine
            .snapshot()
            .ok_or("missing session")?
            .leaderboard()
            .participants[0]
            .total_score
            .get(),
        150
    );
    Ok(())
}

#[test]
fn pause_complete_guard_and_abort_preserve_already_committed_points() -> TestResult {
    let mut engine = opened()?;
    assert!(
        engine
            .execute(
                change("pause", "session-1", SessionTransition::Pause)?,
                time()?
            )
            .is_err()
    );
    assert!(
        engine
            .execute(
                change("complete", "session-1", SessionTransition::Complete)?,
                time()?
            )
            .is_err()
    );
    engine.admit_answer(answer("correct", 3000, "lighter")?, &clock(0)?.epoch)?;
    score(&mut engine)?;
    let result = engine.round_view()?.ok_or("missing view")?.result;
    let aborted = engine.execute(
        change(
            "abort",
            "session-1",
            SessionTransition::Abort {
                reason_code: AbortReason::OperatorRequested,
            },
        )?,
        time()?,
    )?;
    assert_eq!(aborted.event.snapshot().state(), SessionState::Aborted);
    assert_eq!(
        aborted.event.snapshot().leaderboard().participants[0]
            .total_score
            .get(),
        150
    );
    assert_eq!(
        aborted
            .event
            .round_stop()
            .ok_or("missing stop")?
            .checkpoint()
            .result(),
        result.as_ref()
    );
    Ok(())
}

#[test]
fn timing_validation_and_legacy_idle_snapshot_remain_compatible() -> TestResult {
    assert!(RoundTiming::new(DurationMs::new(10001)?, DurationMs::new(1000)?).is_err());
    assert!(RoundTiming::new(DurationMs::ZERO, DurationMs::ZERO).is_err());
    let mut engine = SessionEngine::open(MemoryStore::new()?)?;
    let start = engine.execute(start("session-1")?, time()?)?;
    let json = serde_json::to_value(start.event.snapshot())?;
    assert!(json.get("round_sequence").is_none());
    assert!(json.get("round_state").is_none());
    assert_eq!(
        serde_json::from_value::<SessionSnapshot>(json)?,
        *start.event.snapshot()
    );
    Ok(())
}

#[test]
fn late_voice_ack_is_timeout_even_without_a_timer_poll() -> TestResult {
    let mut engine = opened()?;
    score(&mut engine)?;
    let outcome = engine
        .finish_round_voice(
            &RoundId::new("round-1")?,
            VoiceCompletion::Completed,
            clock(28002)?,
        )?
        .ok_or("no transition")?;
    assert_eq!(
        outcome.event.checkpoint().voice_status(),
        Some(VoiceCompletion::TimedOut)
    );
    Ok(())
}

#[test]
fn seeded_round_replay_matches_live_result_with_varied_deadline_delivery() -> TestResult {
    for seed in 1..=200u64 {
        let mut engine = opened()?;
        let received = 3000 + seed % 10001;
        engine.admit_answer(answer("correct", received, "lighter")?, &clock(0)?.epoch)?;
        let delayed = 13001 + seed % 5000;
        engine.poll_round(clock(delayed)?)?;
        engine.poll_round(clock(delayed)?)?;
        engine.finish_round_voice(
            &RoundId::new("round-1")?,
            VoiceCompletion::Completed,
            clock(delayed + 1)?,
        )?;
        let view = engine.round_view()?.ok_or("missing view")?;
        let store = engine.into_store();
        let mut previous = None;
        for event in store.rounds {
            let restored: RoundEvent = serde_json::from_str(&serde_json::to_string(&event)?)?;
            restored.validate_after(previous.as_ref())?;
            previous = Some(restored.checkpoint().clone());
        }
        let last = previous.ok_or("missing checkpoint")?;
        assert_eq!(last.result(), view.result.as_ref(), "seed {seed}");
        assert_eq!(last.state(), RoundState::ShowingResult);
    }
    Ok(())
}

#[test]
fn next_round_cannot_rewind_same_clock_epoch_but_new_epoch_after_finish_is_safe() -> TestResult {
    let mut engine = opened()?;
    score(&mut engine)?;
    engine.finish_round_voice(
        &RoundId::new("round-1")?,
        VoiceCompletion::Completed,
        clock(13002)?,
    )?;
    assert!(
        engine
            .execute_round(prepare("round-2")?, clock(1)?, timing()?)
            .is_err()
    );
    let mut fresh = clock(1)?;
    fresh.epoch = ClockEpochId::new("epoch-2")?;
    engine.execute_round(prepare("round-2")?, fresh, timing()?)?;
    assert_eq!(engine.round_view()?.ok_or("missing view")?.round_number, 2);
    Ok(())
}
