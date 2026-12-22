use super::*;
use live_quiz_studio_runtime::StudioMode;
use live_quiz_studio_runtime::obs_link::ObsStatus;
use live_quiz_studio_runtime::support_bundle::{HostFacts, SupportBundle};
use serde_json::{Value, json};
use std::path::PathBuf;

fn host(log_path: Option<PathBuf>) -> HostFacts {
    HostFacts {
        app_version: "1.2.3",
        is_debug_build: true,
        os_version: "10.0.19045.1".into(),
        mode: StudioMode::Simulator,
        obs: Some(ObsStatus {
            is_connected: false,
            is_reconnecting: true,
            obs_version: None,
            music_input: Some("Nhạc của An".into()),
            error_code: Some("obs_unreachable"),
            restore_pending: false,
        }),
        youtube: None,
        log_path,
    }
}

#[tokio::test]
async fn bundle_shows_what_happened_in_a_round_but_not_who_answered_or_what() -> support::TestResult
{
    let folder = tempfile::tempdir()?;
    let root = folder.path();
    support::overlay_assets(root)?;
    let profile = StudioMode::Simulator.data_dir(root);
    std::fs::create_dir(&profile)?;
    let mut store = support::seeded_database(&profile)?;
    store.select_installed_pack("package-1")?;
    drop(store);
    let runtime = StudioRuntime::start_in_mode(config(root), StudioMode::Simulator).await?;
    let controls = runtime.simulator_sessions().ok_or("missing controls")?;
    let session = controls
        .start()
        .await?
        .session_id
        .ok_or("missing session")?;
    controls.run_round(&session, "lighter".into()).await?;
    let log = root.join("studio.log");
    std::fs::write(&log, "1700000000 Studio runtime started\n")?;

    let target = root.join("bundle.json");
    SupportBundle::collect(runtime.support_facts(), host(Some(log))).write_to(&target)?;
    runtime.shutdown().await?;

    let text = std::fs::read_to_string(&target)?;
    let bundle: Value = serde_json::from_str(&text)?;
    assert_eq!(bundle["format"], "live-quiz-studio.support-bundle");
    assert_eq!(bundle["version"], 1);
    assert_eq!(bundle["app"]["version"], "1.2.3");
    assert_eq!(bundle["os"]["version"], "10.0.19045.1");
    assert_eq!(bundle["preflight"]["game_pack"], "passed");
    assert_eq!(bundle["obs"]["error_code"], "obs_unreachable");
    assert_eq!(bundle["obs"]["has_music_input"], true);
    assert_eq!(bundle["log"], json!(["1700000000 Studio runtime started"]));
    assert_eq!(bundle["missing_sections"], json!([]));
    assert_eq!(
        bundle["transitions"]["sessions"][0]["session_id"],
        session.as_str()
    );
    let rounds: Vec<_> = bundle["transitions"]["rounds"]
        .as_array()
        .ok_or("missing rounds")?
        .iter()
        .filter_map(|round| round["event_type"].as_str())
        .collect();
    assert!(rounds.starts_with(&["round_prepared", "round_started", "answers_opened"]));
    assert!(rounds.contains(&"round_scored"));
    // The answer, the viewer, the pack title and the OBS source name stay on this computer.
    for private in [
        "lighter",
        "studio-simulator-viewer",
        "Test pack",
        "Nhạc của An",
    ] {
        assert!(!text.contains(private), "{private} leaked");
    }
    Ok(())
}

#[tokio::test]
async fn an_unreadable_log_is_reported_and_the_rest_is_still_exported() -> support::TestResult {
    let folder = tempfile::tempdir()?;
    let root = folder.path();
    support::overlay_assets(root)?;
    let runtime = StudioRuntime::start(config(root)).await?;
    let bundle = SupportBundle::collect(runtime.support_facts(), host(None));
    let missing: Vec<_> = bundle.missing().map(|(code, _)| code).collect();
    assert_eq!(missing, ["log_unreadable"]);
    let view = serde_json::to_value(&bundle)?;
    assert_eq!(view["missing_sections"][0]["section"], "log");
    assert_eq!(view["preflight"]["game_pack"], "blocker");
    assert_eq!(
        view["platforms"],
        json!([{ "platform": "youtube", "is_ready": false }])
    );
    runtime.shutdown().await?;
    Ok(())
}
