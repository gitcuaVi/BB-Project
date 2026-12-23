use super::*;

#[tokio::test]
#[ignore = "Requires Windows OBS Studio, a desktop session and the built Overlay bundle"]
async fn obs_diagnostics_draws_pattern_and_plays_tone_without_a_game_session() -> TestResult {
    let directory = tempfile::tempdir()?;
    let mut run = start_obs(directory.path()).await?;
    let checks = show_pattern_and_play_tone(&mut run).await;
    let engine = run.stop(checks).await?;
    assert!(engine.session_view().is_none());
    drop(engine);
    Ok(directory.close()?)
}

async fn show_pattern_and_play_tone(run: &mut ObsRun) -> TestResult {
    run.add_overlay((1080, 1920)).await?;
    let ObsRun { obs, harness, .. } = run;
    obs.request("SetInputSettings", json!({
        "inputName": INPUT,
        "inputSettings": { "url": format!("http://{}/overlay/obs-diagnostics.html", harness.address) }
    })).await?;

    timeout(Duration::from_secs(20), async {
        loop {
            let frame = obs.capture_picture(Some((180, 320))).await?;
            let pattern = frame
                .pixels()
                .filter(|pixel| {
                    let [red, green, blue] = pixel.0;
                    red < 80 && green > 175 && blue > 145
                })
                .take(100)
                .count()
                == 100;
            if pattern && obs.has_audio_peak {
                break Ok::<_, Box<dyn std::error::Error>>(());
            }
            sleep(Duration::from_millis(100)).await;
        }
    })
    .await
    .map_err(|_| "OBS did not show the diagnostic pattern and tone")??;
    assert_eq!(obs.capture_picture(None).await?.dimensions(), (1080, 1920));
    obs.reset_audio_measurement().await?;
    obs.request("RemoveInput", json!({"inputName": INPUT}))
        .await?;
    Ok(())
}
