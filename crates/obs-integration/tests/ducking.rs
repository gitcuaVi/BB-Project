mod support;

use live_quiz_obs_integration::{
    AudioMixer, DuckError, DuckOutcome, Ducker, ObsClient, ObsEndpoint, ObsError, RestoreOutcome,
};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use support::{TestResult, start};

const DUCKED_DB: f64 = -30.0;

fn journal(directory: &tempfile::TempDir) -> std::path::PathBuf {
    directory.path().join("duck-journal.json")
}

#[derive(Debug, Default)]
struct FakeMixer {
    volumes: Mutex<std::collections::HashMap<String, f64>>,
    fail_set: Mutex<bool>,
}
impl FakeMixer {
    fn with(input: &str, db: f64) -> SharedMixer {
        let mixer = Self::default();
        mixer
            .volumes
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(input.into(), db);
        SharedMixer(Arc::new(mixer))
    }
    fn get(&self, input: &str) -> Option<f64> {
        self.volumes
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(input)
            .copied()
    }
    fn fail_sets(&self, fail: bool) {
        *self.fail_set.lock().unwrap_or_else(PoisonError::into_inner) = fail;
    }
}
#[derive(Clone)]
struct SharedMixer(Arc<FakeMixer>);
impl std::ops::Deref for SharedMixer {
    type Target = FakeMixer;
    fn deref(&self) -> &FakeMixer {
        &self.0
    }
}
impl AudioMixer for SharedMixer {
    async fn volume_db(&self, input: &str) -> Result<f64, ObsError> {
        self.get(input).ok_or(ObsError::Rejected { code: 600 })
    }
    async fn set_volume_db(&self, input: &str, db: f64) -> Result<(), ObsError> {
        if *self.fail_set.lock().unwrap_or_else(PoisonError::into_inner) {
            return Err(ObsError::Closed);
        }
        self.volumes
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(input.into(), db);
        Ok(())
    }
}

#[tokio::test]
async fn ducks_then_restores_the_original_level_and_clears_the_journal() -> TestResult {
    let directory = tempfile::tempdir()?;
    let mixer = FakeMixer::with("Music", -8.0);
    let ducker = Ducker::open(mixer.clone(), journal(&directory))?;
    assert_eq!(ducker.duck("Music", DUCKED_DB).await?, DuckOutcome::Ducked);
    assert_eq!(mixer.get("Music"), Some(DUCKED_DB));
    assert!(journal(&directory).exists());
    assert_eq!(ducker.restore().await?, RestoreOutcome::Restored);
    assert_eq!(mixer.get("Music"), Some(-8.0));
    assert!(!journal(&directory).exists());
    Ok(())
}

#[tokio::test]
async fn repeated_duck_and_restore_never_lose_the_original_level() -> TestResult {
    let directory = tempfile::tempdir()?;
    let mixer = FakeMixer::with("Music", -8.0);
    let ducker = Ducker::open(mixer.clone(), journal(&directory))?;
    ducker.duck("Music", DUCKED_DB).await?;
    // Một voice job thứ hai (replay) bắt đầu trong lúc đang giảm.
    assert_eq!(
        ducker.duck("Music", DUCKED_DB).await?,
        DuckOutcome::AlreadyDucked
    );
    assert_eq!(ducker.restore().await?, RestoreOutcome::Restored);
    assert_eq!(ducker.restore().await?, RestoreOutcome::NothingToRestore);
    assert_eq!(mixer.get("Music"), Some(-8.0));
    Ok(())
}

#[tokio::test]
async fn music_already_quieter_than_the_target_is_left_alone() -> TestResult {
    let directory = tempfile::tempdir()?;
    let mixer = FakeMixer::with("Music", -40.0);
    let ducker = Ducker::open(mixer.clone(), journal(&directory))?;
    assert_eq!(
        ducker.duck("Music", DUCKED_DB).await?,
        DuckOutcome::NotNeeded
    );
    assert_eq!(mixer.get("Music"), Some(-40.0));
    assert!(!journal(&directory).exists());
    assert_eq!(ducker.restore().await?, RestoreOutcome::NothingToRestore);
    Ok(())
}

#[tokio::test]
async fn a_crash_while_ducked_is_repaired_by_the_next_run() -> TestResult {
    let directory = tempfile::tempdir()?;
    let mixer = FakeMixer::with("Music", -8.0);
    {
        let ducker = Ducker::open(mixer.clone(), journal(&directory))?;
        ducker.duck("Music", DUCKED_DB).await?;
        // Studio chết: ducker bị drop mà không restore.
    }
    assert_eq!(mixer.get("Music"), Some(DUCKED_DB));
    let next_run = Ducker::open(mixer.clone(), journal(&directory))?;
    assert!(next_run.has_pending_restore().await);
    assert_eq!(next_run.restore().await?, RestoreOutcome::Restored);
    assert_eq!(mixer.get("Music"), Some(-8.0));
    Ok(())
}

#[tokio::test]
async fn ducking_after_a_crash_keeps_the_saved_original_not_the_ducked_level() -> TestResult {
    let directory = tempfile::tempdir()?;
    let mixer = FakeMixer::with("Music", -8.0);
    Ducker::open(mixer.clone(), journal(&directory))?
        .duck("Music", DUCKED_DB)
        .await?;
    let next_run = Ducker::open(mixer.clone(), journal(&directory))?;
    next_run.duck("Music", DUCKED_DB).await?;
    next_run.restore().await?;
    assert_eq!(mixer.get("Music"), Some(-8.0));
    Ok(())
}

#[tokio::test]
async fn a_failed_restore_keeps_the_journal_so_it_can_be_retried() -> TestResult {
    let directory = tempfile::tempdir()?;
    let mixer = FakeMixer::with("Music", -8.0);
    let ducker = Ducker::open(mixer.clone(), journal(&directory))?;
    ducker.duck("Music", DUCKED_DB).await?;
    mixer.fail_sets(true);
    assert!(matches!(
        ducker.restore().await,
        Err(DuckError::Obs(ObsError::Closed))
    ));
    assert!(journal(&directory).exists());
    assert!(ducker.has_pending_restore().await);
    mixer.fail_sets(false);
    assert_eq!(ducker.restore().await?, RestoreOutcome::Restored);
    assert_eq!(mixer.get("Music"), Some(-8.0));
    Ok(())
}

#[tokio::test]
async fn a_failed_duck_after_journaling_is_still_restorable() -> TestResult {
    let directory = tempfile::tempdir()?;
    let mixer = FakeMixer::with("Music", -8.0);
    let ducker = Ducker::open(mixer.clone(), journal(&directory))?;
    mixer.fail_sets(true);
    assert!(ducker.duck("Music", DUCKED_DB).await.is_err());
    mixer.fail_sets(false);
    assert_eq!(ducker.restore().await?, RestoreOutcome::Restored);
    assert_eq!(mixer.get("Music"), Some(-8.0));
    Ok(())
}

#[tokio::test]
async fn switching_inputs_restores_the_previous_one_first() -> TestResult {
    let directory = tempfile::tempdir()?;
    let mixer = FakeMixer::with("Music", -8.0);
    mixer
        .volumes
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert("Ambience".into(), -5.0);
    let ducker = Ducker::open(mixer.clone(), journal(&directory))?;
    ducker.duck("Music", DUCKED_DB).await?;
    ducker.duck("Ambience", DUCKED_DB).await?;
    assert_eq!(mixer.get("Music"), Some(-8.0));
    ducker.restore().await?;
    assert_eq!(mixer.get("Ambience"), Some(-5.0));
    Ok(())
}

#[tokio::test]
async fn rejects_invalid_levels_and_corrupt_journals() -> TestResult {
    let directory = tempfile::tempdir()?;
    let mixer = FakeMixer::with("Music", -8.0);
    let ducker = Ducker::open(mixer.clone(), journal(&directory))?;
    for level in [f64::NAN, -101.0, 30.0] {
        assert!(matches!(
            ducker.duck("Music", level).await,
            Err(DuckError::InvalidLevel)
        ));
    }
    assert_eq!(mixer.get("Music"), Some(-8.0));
    // A torn, oversized or hostile journal is set aside instead of blocking every connection,
    // and it never makes Studio touch an input.
    for corrupt in [
        "not json".to_owned(),
        String::new(),
        r#"{"input":"Music"}"#.to_owned(),
        r#"{"input":"M","original_db":999}"#.to_owned(),
        r#"{"input":"","original_db":-8}"#.to_owned(),
        "{\"input\":\"bad\\nname\",\"original_db\":-8}".to_owned(),
        format!(r#"{{"input":"{}","original_db":-8}}"#, "x".repeat(300)),
        " ".repeat(5000),
    ] {
        std::fs::write(journal(&directory), &corrupt)?;
        let reopened = Ducker::open(mixer.clone(), journal(&directory))?;
        assert!(!reopened.has_pending_restore().await, "{corrupt:.40}");
        assert!(!journal(&directory).exists());
        assert!(directory.path().join("duck-journal.corrupt").exists());
    }
    assert_eq!(mixer.get("Music"), Some(-8.0));
    Ok(())
}

#[tokio::test]
async fn ducks_and_recovers_music_on_a_real_obs_connection() -> TestResult {
    let directory = tempfile::tempdir()?;
    let obs = start(None).await?;
    obs.state().volumes.insert("Music".into(), -9.0);
    let endpoint = ObsEndpoint::loopback(obs.port);
    let connect = || ObsClient::connect(&endpoint, None, Duration::from_secs(3));
    {
        let ducker = Ducker::open(connect().await?, journal(&directory))?;
        ducker.duck("Music", DUCKED_DB).await?;
        assert_eq!(obs.state().volumes.get("Music"), Some(&DUCKED_DB));
    }
    let recovered = Ducker::open(connect().await?, journal(&directory))?;
    recovered.restore().await?;
    assert_eq!(obs.state().volumes.get("Music"), Some(&-9.0));
    Ok(())
}
