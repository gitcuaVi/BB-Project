use super::*;
use tokio::time::{Instant, timeout_at};

fn seconds(name: &str, default: u64, maximum: u64) -> TestResult<Duration> {
    let value = match std::env::var(name) {
        Ok(value) => value.parse::<u64>()?,
        Err(std::env::VarError::NotPresent) => default,
        Err(error) => return Err(error.into()),
    };
    if !(1..=maximum).contains(&value) {
        return Err(format!("{name} must be between 1 and {maximum} seconds").into());
    }
    Ok(Duration::from_secs(value))
}

async fn check_session(
    harness: &Harness,
    obs: &mut ObsClient,
    database: &rusqlite::Connection,
    index: u64,
) -> TestResult {
    let session = format!("soak-session-{index}");
    let round_id = format!("soak-round-{index}");
    let started = harness.command(start_session(&session)).await?;
    assert_eq!(started["outcome"], "accepted", "start session {index}");
    let prepared = harness
        .command(command(
            &round_id,
            "prepare_round",
            Some(&session),
            json!({}),
        ))
        .await?;
    assert_eq!(prepared["outcome"], "accepted", "prepare round {index}");
    let round = json!({"round_id":round_id});
    let started = harness
        .command(command(
            &format!("start-{index}"),
            "start_round",
            Some(&session),
            round.clone(),
        ))
        .await?;
    assert_eq!(started["outcome"], "accepted", "start round {index}");
    obs.wait_for_picture().await?;
    harness.clock.advance(3100);
    harness
        .until_accepted(&format!("close-{index}"), |id| {
            command(id, "close_round", Some(&session), round.clone())
        })
        .await?;
    obs.wait_for_voice(database, &round_id).await?;
    obs.reset_audio_measurement().await?;
    let complete = harness
        .command(command(
            &format!("complete-{index}"),
            "complete_session",
            Some(&session),
            json!({}),
        ))
        .await?;
    assert_eq!(complete["outcome"], "accepted", "complete session {index}");
    Ok(())
}

#[tokio::test]
#[ignore = "Long-running Windows OBS test. Select explicitly by name"]
async fn obs_browser_source_soak() -> TestResult {
    let duration = seconds("LQS_TEST_OBS_SOAK_SECONDS", 14_400, 86_400)?;
    let interval = seconds("LQS_TEST_OBS_SOAK_INTERVAL_SECONDS", 60, 600)?;
    let directory = tempfile::tempdir()?;
    let mut run = start_obs(directory.path()).await?;
    let checks = probe_until_done(&mut run, directory.path(), duration, interval).await;
    drop(run.stop(checks).await?);
    Ok(directory.close()?)
}

async fn probe_until_done(
    run: &mut ObsRun,
    directory: &Path,
    duration: Duration,
    interval: Duration,
) -> TestResult {
    run.add_overlay((1080, 1920)).await?;
    let ObsRun {
        process,
        obs,
        harness,
    } = run;
    let database = rusqlite::Connection::open(directory.join("local.sqlite"))?;
    let mut gpu = gpu::GpuMonitor::start(process.id())?;
    let started = Instant::now();
    let deadline = started + duration;
    let mut checked = 0;
    loop {
        let probe_started = Instant::now();
        checked += 1;
        check_session(harness, obs, &database, checked).await?;
        let stats = obs.request("GetStats", json!({})).await?;
        let memory = memory::ObsMemory::measure(process.id())?;
        let gpu = gpu.usage().await?;
        println!(
            "OBS soak probe={checked} elapsed_s={} obs_memory_mb={} render_skipped_frames={} {memory} {gpu}",
            started.elapsed().as_secs(),
            stats["memoryUsage"],
            stats["renderSkippedFrames"],
        );
        // Always run a final probe that starts at or after the requested duration.
        if probe_started >= deadline {
            break;
        }
        let next = (probe_started + interval).min(deadline);
        // Consume mixer messages throughout the idle period so checks see fresh samples.
        while Instant::now() < next {
            if let Ok(message) = timeout_at(next, obs.receive()).await {
                message?;
            }
        }
    }
    obs.request("RemoveInput", json!({"inputName": INPUT}))
        .await?;
    println!(
        "OBS soak complete elapsed_s={} probes={checked}",
        started.elapsed().as_secs()
    );
    Ok(())
}
