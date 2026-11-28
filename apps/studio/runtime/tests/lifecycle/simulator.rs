use super::*;
use live_quiz_game_engine::SessionEngine;
use live_quiz_local_api::voice::OverlayClientId;
use live_quiz_persistence_sqlite::LocalDatabase;
use live_quiz_studio_runtime::StudioMode;
use reqwest::{Client, Response, StatusCode};
use serde_json::Value;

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
