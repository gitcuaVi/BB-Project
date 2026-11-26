use super::*;

fn replay(id: &str) -> Result<RoundCommand, Box<dyn std::error::Error>> {
    Ok(RoundCommand::ReplayVoice {
        command_id: CommandId::new(id)?,
        session_id: SessionId::new("session-1")?,
        round_id: RoundId::new("round-1")?,
    })
}
fn status(database: &LocalDatabase, job: &str) -> Result<String, Box<dyn std::error::Error>> {
    Ok(database.connection.query_row(
        "SELECT status FROM voice_jobs WHERE voice_job_id=?1",
        [job],
        |row| row.get(0),
    )?)
}

#[test]
fn replay_rolls_back_then_restores_without_audio_and_rebases_only_after_recovery() -> TestResult {
    for trigger in [
        "CREATE TRIGGER fail_replay BEFORE INSERT ON voice_jobs BEGIN SELECT RAISE(ABORT,'injected'); END;",
        "CREATE TRIGGER fail_replay BEFORE INSERT ON round_audit BEGIN SELECT RAISE(ABORT,'injected'); END;",
        "CREATE TRIGGER fail_replay BEFORE INSERT ON runtime_snapshots BEGIN SELECT RAISE(ABORT,'injected'); END;",
        "CREATE TRIGGER fail_replay BEFORE UPDATE ON rounds BEGIN SELECT RAISE(ABORT,'injected'); END;",
    ] {
        let directory = tempfile::tempdir()?;
        let path = directory.path().join("replay.sqlite");
        let database = LocalDatabase::open(&path)?;
        seed_pack(&database)?;
        let mut engine = at(database, RoundState::ShowingResult)?;
        let before = engine.snapshot();
        let observer = LocalDatabase::open(&path)?;
        observer.connection.execute_batch(trigger)?;
        assert!(
            engine
                .execute_round(replay("replay-1")?, clock(13003)?, RoundTiming::standard()?)
                .is_err()
        );
        assert_eq!(engine.snapshot(), before);
        assert_eq!(count(&observer, "voice_jobs")?, 1);
        assert_eq!(status(&observer, "round-1")?, "completed");
        observer
            .connection
            .execute_batch("DROP TRIGGER fail_replay")?;
        let accepted =
            engine.execute_round(replay("replay-1")?, clock(13003)?, RoundTiming::standard()?)?;
        assert_eq!(count(&observer, "voice_jobs")?, 2);
        assert_eq!(count(&observer, "round_results")?, 1);
        let board = engine.snapshot().ok_or("session")?.leaderboard().clone();
        drop(engine);
        let (mut restored, _) = SessionEngine::restore(LocalDatabase::open(&path)?)?;
        assert!(restored.needs_round_recovery());
        assert!(restored.round_view().is_err());
        let retried =
            restored.execute_round(replay("replay-1")?, clock(0)?, RoundTiming::standard()?)?;
        assert!(retried.was_replayed);
        assert_eq!(retried.event, accepted.event);
        assert_eq!(count(&observer, "voice_jobs")?, 2);
        assert!(
            restored
                .execute_round(replay("replay-2")?, clock(0)?, RoundTiming::standard()?)
                .is_err()
        );
        restored.continue_recovered(CommandId::new("recovery")?)?;
        assert_eq!(status(&observer, "round-1")?, "completed");
        assert_eq!(status(&observer, "replay-1")?, "cancelled");
        let fresh = RoundClock {
            epoch: ClockEpochId::new("epoch-2")?,
            now: MonotonicMs::new(1)?,
        };
        restored.execute_round(replay("replay-2")?, fresh.clone(), RoundTiming::standard()?)?;
        assert!(
            restored
                .finish_round_voice(
                    &RoundId::new("replay-1")?,
                    VoiceCompletion::Completed,
                    fresh.clone()
                )?
                .is_none()
        );
        restored.finish_round_voice(
            &RoundId::new("replay-2")?,
            VoiceCompletion::Completed,
            fresh,
        )?;
        assert_eq!(restored.snapshot().ok_or("session")?.leaderboard(), &board);
        drop(restored);
        let (restored, _) = SessionEngine::restore(LocalDatabase::open(&path)?)?;
        assert!(!restored.needs_round_recovery());
        assert_eq!(
            restored.round_view()?.ok_or("round")?.round_state,
            RoundState::ShowingResult
        );
        assert_eq!(count(&observer, "voice_jobs")?, 3);
        assert_eq!(count(&observer, "round_results")?, 1);
    }
    Ok(())
}

#[test]
fn replay_recovery_checks_prior_voice_jobs_and_rejects_unknown_or_missing_rows() -> TestResult {
    for corruption in [
        "UPDATE voice_jobs SET status='queued' WHERE voice_job_id='round-1'",
        "DELETE FROM voice_jobs WHERE voice_job_id='round-1'",
        "INSERT INTO voice_jobs(voice_job_id,session_id,round_id,status) VALUES ('unknown','session-1','round-1','queued')",
    ] {
        let database = LocalDatabase::in_memory()?;
        seed_pack(&database)?;
        let mut engine = at(database, RoundState::ShowingResult)?;
        engine.execute_round(replay("replay-1")?, clock(13003)?, RoundTiming::standard()?)?;
        let database = engine.into_store();
        database.connection.execute_batch(corruption)?;
        assert!(SessionEngine::restore(database).is_err());
    }
    Ok(())
}
