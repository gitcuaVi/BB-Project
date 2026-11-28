use super::*;
use live_quiz_game_engine::SessionEngine;
use live_quiz_local_api::voice::OverlayClientId;
use live_quiz_persistence_sqlite::LocalDatabase;
use live_quiz_studio_runtime::StudioMode;
use live_quiz_studio_runtime::simulator_session::SimulatorSessionError;
use reqwest::{Client, Response, StatusCode};
use serde_json::Value;

#[tokio::test]
async fn native_simulator_scenario_scores_once_and_persists_the_result() -> support::TestResult {
    let folder = tempfile::tempdir()?;
    let root = folder.path();
    support::overlay_assets(root)?;
    let profile = StudioMode::Simulator.data_dir(root);
    std::fs::create_dir(&profile)?;
    let mut store = support::seeded_database(&profile)?;
    store.select_installed_pack("package-1")?;
    drop(store);

    let runtime = StudioRuntime::start_in_mode(config(root), StudioMode::Simulator).await?;
    let controls = runtime
        .simulator_sessions()
        .ok_or("missing Simulator controls")?;
    let old_session = controls
        .start()
        .await?
        .session_id
        .ok_or("missing first session")?;
    controls.abort(&old_session).await?;
    let session = controls
        .start()
        .await?
        .session_id
        .ok_or("missing second session")?;
    assert!(matches!(
        controls.run_round(&old_session, "lighter".into()).await,
        Err(SimulatorSessionError::SessionChanged)
    ));
    assert!(matches!(
        controls.run_round(&session, " ".into()).await,
        Err(SimulatorSessionError::InvalidAnswer)
    ));
    let (result, concurrent) = tokio::join!(
        controls.run_round(&session, " lighter ".into()),
        controls.run_round(&session, "wrong".into()),
    );
    assert!(matches!(
        concurrent,
        Err(SimulatorSessionError::RoundRunning)
    ));
    let result = result?;
    assert_eq!(result.accepted_comments, 1);
    assert_eq!(result.correct_viewers, 1);
    assert!(result.ignored_duplicate);
    runtime.shutdown().await?;

    let (engine, _) = SessionEngine::restore(LocalDatabase::open(profile.join("local.sqlite"))?)?;
    let snapshot = engine.snapshot().ok_or("missing persisted session")?;
    assert_eq!(snapshot.session_id().as_str(), session);
    let participants = &snapshot.leaderboard().participants;
    assert_eq!(participants.len(), 1);
    assert_eq!(
        participants[0].participant.key().user_id.as_str(),
        "studio-simulator-viewer"
    );
    assert_eq!(participants[0].correct_answers_count.get(), 1);
    assert!(participants[0].total_score.get() > 0);
    assert!(!root.join("local.sqlite").exists());
    Ok(())
}

#[tokio::test]
async fn native_simulator_session_controls_are_idempotent_and_restore_open_sessions()
-> support::TestResult {
    let folder = tempfile::tempdir()?;
    let root = folder.path();
    support::overlay_assets(root)?;
    let live = StudioRuntime::start(config(root)).await?;
    assert!(live.simulator_sessions().is_none());
    live.shutdown().await?;

    let mut runtime = StudioRuntime::start_in_mode(config(root), StudioMode::Simulator).await?;
    let controls = runtime
        .simulator_sessions()
        .ok_or("Simulator controls missing")?;
    assert!(matches!(
        controls.start().await,
        Err(SimulatorSessionError::NoPack)
    ));
    drop(support::seeded_database(
        &StudioMode::Simulator.data_dir(root),
    )?);
    let selected = runtime.select_pack("package-1")?;
    assert_eq!(
        controls.status().await?.selected_pack_title,
        Some(selected.title)
    );
    let ready = runtime.preflight();
    runtime.update_preflight(PreflightReport {
        connector: CheckStatus::Blocker,
        ..ready
    });
    assert!(matches!(
        controls.start().await,
        Err(SimulatorSessionError::Command(
            live_quiz_local_api::commands::NativeSessionError::PreflightBlocked
        ))
    ));
    runtime.update_preflight(ready);
    let first = controls
        .start()
        .await?
        .session_id
        .ok_or("Simulator session not started")?;
    assert_eq!(
        controls.start().await?.session_id.as_deref(),
        Some(first.as_str())
    );
    assert!(matches!(
        controls.abort("older-session").await,
        Err(SimulatorSessionError::SessionChanged)
    ));
    runtime.shutdown().await?;

    let restarted = StudioRuntime::start_in_mode(config(root), StudioMode::Simulator).await?;
    let controls = restarted
        .simulator_sessions()
        .ok_or("Simulator controls missing after restart")?;
    assert_eq!(
        controls.status().await?.session_id.as_deref(),
        Some(first.as_str())
    );
    for _ in 0..2 {
        assert!(controls.abort(&first).await?.session_id.is_none());
    }
    let second = controls
        .start()
        .await?
        .session_id
        .ok_or("second Simulator session missing")?;
    assert_ne!(first, second);
    assert!(matches!(
        controls.abort(&first).await,
        Err(SimulatorSessionError::SessionChanged)
    ));
    assert_eq!(
        controls.status().await?.session_id.as_deref(),
        Some(second.as_str())
    );
    controls.abort(&second).await?;
    restarted.shutdown().await?;
    Ok(())
}

#[tokio::test]
async fn simulator_mode_keeps_ingress_and_sessions_separate_from_live() -> support::TestResult {
    let folder = tempfile::tempdir()?;
    let root = folder.path();
    support::overlay_assets(root)?;
    let profile = StudioMode::Simulator.data_dir(root);
    std::fs::create_dir(&profile)?;
    let mut store = support::seeded_database(&profile)?;
    store.select_installed_pack("package-1")?;
    drop(store);

    let mut live = StudioRuntime::start(config(root)).await?;
    let simulator = StudioRuntime::start_in_mode(config(root), StudioMode::Simulator).await?;
    assert_eq!(live.preflight().connector, CheckStatus::Blocker);
    assert!(live.pack_picker_page(None)?.packs.is_empty());
    assert_eq!(simulator.preflight().connector, CheckStatus::Passed);
    let web = Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(5))
        .build()?;
    let ready = web
        .get(format!("http://{}/ready", simulator.address()))
        .send()
        .await?;
    assert_eq!(ready.status(), StatusCode::OK);
    assert!(root.join("local-api.lock").is_file());
    assert!(profile.join("local-api.lock").is_file());

    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../../contracts/fixtures/platform-event/valid/connector-status-reconnecting.json"
    ))?;
    let platform_event = fixture["message"].clone();
    let mut simulator_event = platform_event.clone();
    simulator_event["platform"] = "simulator".into();
    assert_eq!(
        post(
            &web,
            &live,
            "events",
            live.control_token().expose(),
            &simulator_event
        )
        .await?
        .status(),
        StatusCode::SERVICE_UNAVAILABLE
    );
    assert_eq!(
        post(
            &web,
            &simulator,
            "events",
            live.control_token().expose(),
            &simulator_event
        )
        .await?
        .status(),
        StatusCode::UNAUTHORIZED
    );
    let overlay = simulator.issue_overlay(OverlayClientId::new("test-overlay")?)?;
    assert_eq!(
        post(
            &web,
            &simulator,
            "events",
            overlay.expose(),
            &simulator_event
        )
        .await?
        .status(),
        StatusCode::FORBIDDEN
    );

    let control = simulator.control_token().expose();
    let started = post(
        &web,
        &simulator,
        "commands",
        control,
        &support::start_session("simulator-isolated-session"),
    )
    .await?;
    assert_eq!(json_response(started).await?["outcome"], "accepted");
    let reply = post(&web, &simulator, "events", control, &platform_event).await?;
    assert_eq!(json_response(reply).await?["code"], "wrong_source");
    let reply = post(&web, &simulator, "events", control, &simulator_event).await?;
    assert_eq!(json_response(reply).await?["status"], "accepted");

    simulator.shutdown().await?;
    live.shutdown().await?;
    let (live_engine, _) = SessionEngine::restore(LocalDatabase::open(root.join("local.sqlite"))?)?;
    assert!(live_engine.session_view().is_none());
    let (simulator_engine, _) =
        SessionEngine::restore(LocalDatabase::open(profile.join("local.sqlite"))?)?;
    let session = simulator_engine
        .session_view()
        .ok_or("missing simulator session")?;
    assert_eq!(session.session_id.as_str(), "simulator-isolated-session");
    Ok(())
}

async fn post(
    web: &Client,
    runtime: &StudioRuntime,
    operation: &str,
    token: &str,
    payload: &Value,
) -> reqwest::Result<Response> {
    web.post(format!("http://{}/control/{operation}", runtime.address()))
        .bearer_auth(token)
        .header("Content-Type", "application/json")
        .body(payload.to_string())
        .send()
        .await
}

async fn json_response(response: Response) -> support::TestResult<Value> {
    Ok(serde_json::from_str(
        &response.error_for_status()?.text().await?,
    )?)
}
