mod support;
use live_quiz_domain::{Platform, RoundState};
use live_quiz_game_engine::*;
use support::*;

#[test]
fn transition_table_is_exhaustive_for_every_state_and_action() {
    let actions = [
        SessionTransition::Pause,
        SessionTransition::Resume,
        SessionTransition::Complete,
        SessionTransition::Abort {
            reason_code: AbortReason::OperatorRequested,
        },
    ];
    let expected = [
        vec![
            Some(SessionState::Paused),
            None,
            Some(SessionState::Completed),
            Some(SessionState::Aborted),
        ],
        vec![
            None,
            Some(SessionState::Active),
            Some(SessionState::Completed),
            Some(SessionState::Aborted),
        ],
        vec![None; 4],
        vec![None; 4],
    ];
    for (state, outcomes) in [
        SessionState::Active,
        SessionState::Paused,
        SessionState::Completed,
        SessionState::Aborted,
    ]
    .into_iter()
    .zip(expected)
    {
        for (action, target) in actions.into_iter().zip(outcomes) {
            assert_eq!(action.target(state).ok(), target, "{state:?} {action:?}");
        }
    }
}

#[test]
fn lifecycle_pins_version_and_emits_every_transition_with_final_abort_snapshot() -> TestResult {
    let mut engine = SessionEngine::open(MemoryStore::new()?)?;
    engine.execute(start("session-1")?, time()?)?;
    let pinned = engine
        .snapshot()
        .ok_or("missing session")?
        .game_pack()
        .clone();
    engine.execute(
        change("pause", "session-1", SessionTransition::Pause)?,
        time()?,
    )?;
    engine.execute(
        change("resume", "session-1", SessionTransition::Resume)?,
        time()?,
    )?;
    let outcome = engine.execute(
        change(
            "abort",
            "session-1",
            SessionTransition::Abort {
                reason_code: AbortReason::OperatorRequested,
            },
        )?,
        time()?,
    )?;
    assert_eq!(outcome.event.kind(), SessionEventKind::SessionAborted);
    let snapshot = engine.snapshot().ok_or("missing session")?;
    assert_eq!(snapshot.game_pack(), &pinned);
    assert_eq!(snapshot.state(), SessionState::Aborted);
    assert_eq!(snapshot.ended_at(), Some(time()?));
    assert_eq!(snapshot.round_state(), RoundState::Idle);
    let store = engine.into_store();
    assert_eq!(store.events.len(), 4);
    assert_eq!(store.events[3].snapshot(), &snapshot);
    Ok(())
}

#[test]
fn cannot_start_two_sessions_but_new_start_after_terminal_resets_registry() -> TestResult {
    let mut engine = SessionEngine::open(MemoryStore::new()?)?;
    engine.execute(start("first")?, time()?)?;
    engine.record_participant(&participant(Platform::Youtube, "Viewer")?)?;
    assert!(matches!(
        engine.execute(start("second")?, time()?),
        Err(EngineError::Session(SessionError::SessionInUse))
    ));
    engine.execute(
        change("complete", "first", SessionTransition::Complete)?,
        time()?,
    )?;
    engine.execute(start("second")?, time()?)?;
    let snapshot = engine.snapshot().ok_or("missing session")?;
    assert!(snapshot.leaderboard().participants.is_empty());
    assert_eq!(snapshot.session_id().as_str(), "second");
    Ok(())
}

#[test]
fn participant_identity_is_platform_scoped_idempotent_and_cannot_mutate_paused_or_final()
-> TestResult {
    let mut engine = SessionEngine::open(MemoryStore::new()?)?;
    let viewer = participant(Platform::Youtube, "Viewer")?;
    assert!(matches!(
        engine.record_participant(&viewer),
        Err(SessionError::NoSession)
    ));
    engine.execute(start("session-1")?, time()?)?;
    assert_eq!(engine.record_participant(&viewer)?, 0);
    assert_eq!(
        engine.record_participant(&participant(Platform::Youtube, "Renamed")?)?,
        0
    );
    assert_eq!(
        engine.record_participant(&participant(Platform::Simulator, "Viewer")?)?,
        1
    );
    engine.execute(
        change("pause", "session-1", SessionTransition::Pause)?,
        time()?,
    )?;
    let paused = engine.snapshot();
    assert!(engine.record_participant(&viewer).is_err());
    assert_eq!(engine.snapshot(), paused);
    let restored = SessionEngine::open(engine.into_store())?;
    let snapshot = restored.snapshot().ok_or("missing restored session")?;
    assert_eq!(snapshot.leaderboard().participants.len(), 2);
    assert_eq!(
        snapshot.leaderboard().participants[0]
            .participant
            .display_name()
            .as_str(),
        "Renamed"
    );
    assert_eq!(snapshot.leaderboard().participants[0].total_score.get(), 0);
    Ok(())
}

#[test]
fn retry_returns_original_receipt_without_rolling_back_current_session() -> TestResult {
    let mut engine = SessionEngine::open(MemoryStore::new()?)?;
    let original = engine.execute(start("session-1")?, time()?)?;
    engine.execute(
        change("complete", "session-1", SessionTransition::Complete)?,
        time()?,
    )?;
    engine.execute(start("session-2")?, time()?)?;
    let before = engine.snapshot();
    let retry = engine.execute(start("session-1")?, SessionTime::from_unix_millis(1)?)?;
    assert!(retry.was_replayed);
    assert_eq!(retry.event, original.event);
    assert_eq!(engine.snapshot(), before);
    let conflict = change("session-1", "session-2", SessionTransition::Pause)?;
    assert!(matches!(
        engine.execute(conflict, time()?),
        Err(EngineError::Session(SessionError::CommandConflict))
    ));
    Ok(())
}

#[test]
fn commit_failure_never_advances_state_or_loses_volatile_registry() -> TestResult {
    let store = MemoryStore::new()?;
    let fail = store.fail.clone();
    let mut engine = SessionEngine::open(store)?;
    fail.set(true);
    assert!(engine.execute(start("session-1")?, time()?).is_err());
    assert!(engine.snapshot().is_none());
    fail.set(false);
    engine.execute(start("session-1")?, time()?)?;
    engine.record_participant(&participant(Platform::Youtube, "Viewer")?)?;
    let before = engine.snapshot();
    fail.set(true);
    assert!(
        engine
            .execute(
                change(
                    "abort",
                    "session-1",
                    SessionTransition::Abort {
                        reason_code: AbortReason::OperatorRequested
                    }
                )?,
                time()?
            )
            .is_err()
    );
    assert_eq!(engine.snapshot(), before);
    fail.set(false);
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
    Ok(())
}

#[test]
fn expected_state_wrong_session_and_invalid_transition_leave_state_unchanged() -> TestResult {
    let mut engine = SessionEngine::open(MemoryStore::new()?)?;
    engine.execute(start("session-1")?, time()?)?;
    let before = engine.snapshot();
    let mut command = change("pause", "session-1", SessionTransition::Pause)?;
    if let SessionCommand::Transition { expected_state, .. } = &mut command {
        *expected_state = Some(SessionState::Paused);
    }
    assert!(matches!(
        engine.execute(command, time()?),
        Err(EngineError::Session(SessionError::ExpectedStateMismatch))
    ));
    assert!(
        engine
            .execute(
                change("foreign", "another", SessionTransition::Pause)?,
                time()?
            )
            .is_err()
    );
    assert!(
        engine
            .execute(
                change("resume", "session-1", SessionTransition::Resume)?,
                time()?
            )
            .is_err()
    );
    assert_eq!(engine.snapshot(), before);
    Ok(())
}

#[test]
fn replay_rejects_tampered_revision_pin_state_and_final_metadata() -> TestResult {
    let mut engine = SessionEngine::open(MemoryStore::new()?)?;
    let start = engine.execute(start("session-1")?, time()?)?.event;
    let aborted = engine
        .execute(
            change(
                "abort",
                "session-1",
                SessionTransition::Abort {
                    reason_code: AbortReason::RecoveryTerminated,
                },
            )?,
            time()?,
        )?
        .event;
    for field in ["revision", "game_pack", "session_state", "ended_at"] {
        let mut value = serde_json::to_value(&aborted)?;
        match field {
            "revision" => value["snapshot"][field] = 9.into(),
            "game_pack" => value["snapshot"][field]["game_pack_version"] = "2.0.0".into(),
            "session_state" => value["snapshot"][field] = "completed".into(),
            _ => value["snapshot"][field] = serde_json::Value::Null,
        }
        if let Ok(event) = serde_json::from_value::<SessionEvent>(value) {
            assert!(
                event.validate_after(Some(start.snapshot())).is_err(),
                "{field}"
            );
        }
    }
    Ok(())
}

#[test]
fn seeded_lifecycle_replay_matches_committed_snapshot_after_every_transition() -> TestResult {
    for seed in 1u64..=250 {
        let mut random = seed;
        let mut engine = SessionEngine::open(MemoryStore::new()?)?;
        engine.execute(start("session-1")?, time()?)?;
        for index in 0..24 {
            random = random.wrapping_mul(6364136223846793005).wrapping_add(1);
            let state = engine.snapshot().ok_or("missing session")?.state();
            if state.is_terminal() {
                break;
            }
            if state == SessionState::Active {
                engine.record_participant(&participant(
                    Platform::Simulator,
                    &format!("Viewer {index}"),
                )?)?;
            }
            let action = match random % 4 {
                0 => SessionTransition::Pause,
                1 => SessionTransition::Resume,
                2 => SessionTransition::Complete,
                _ => SessionTransition::Abort {
                    reason_code: AbortReason::OperatorRequested,
                },
            };
            let command = change(&format!("command-{index}"), "session-1", action)?;
            let before = engine.snapshot();
            let result = engine.execute(command, time()?);
            if result.is_err() {
                assert_eq!(engine.snapshot(), before, "seed {seed}");
            }
        }
        let expected = engine.snapshot().ok_or("missing session")?;
        let store = engine.into_store();
        let mut replay = None;
        for event in &store.events {
            let restored: SessionEvent = serde_json::from_str(&serde_json::to_string(event)?)?;
            restored.validate_after(replay.as_ref())?;
            replay = Some(restored.snapshot().clone());
        }
        let committed = store.events.last().ok_or("missing audit")?.snapshot();
        assert_eq!(replay.as_ref(), Some(committed), "seed {seed}");
        // Volatile registrations are only checkpointed by a successful lifecycle transition.
        assert_eq!(expected.state(), committed.state());
        assert_eq!(expected.revision(), committed.revision());
    }
    Ok(())
}

#[test]
fn retry_of_start_preserves_uncheckpointed_registry() -> TestResult {
    let mut engine = SessionEngine::open(MemoryStore::new()?)?;
    engine.execute(start("session-1")?, time()?)?;
    engine.record_participant(&participant(Platform::Youtube, "Viewer")?)?;
    let before = engine.snapshot();
    assert!(engine.execute(start("session-1")?, time()?)?.was_replayed);
    assert_eq!(engine.snapshot(), before);
    Ok(())
}
