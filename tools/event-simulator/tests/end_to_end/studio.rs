use super::*;
use live_quiz_studio_runtime::{RuntimeConfig, StudioMode, StudioRuntime};
use serde_json::Value;
use std::{
    path::PathBuf,
    process::Stdio,
    time::{Duration, Instant},
};
use tokio::{
    process::Command,
    time::{sleep, timeout},
};

#[tokio::test]
async fn simulator_cli_scores_an_isolated_studio_round_once() -> TestResult {
    let directory = tempfile::tempdir()?;
    let root = directory.path();
    overlay_assets(root)?;
    let profile = StudioMode::Simulator.data_dir(root);
    std::fs::create_dir(&profile)?;
    let mut database = seeded_database(&profile)?;
    database.select_installed_pack("package-1")?;
    drop(database);
    let runtime = StudioRuntime::start_in_mode(
        RuntimeConfig {
            data_dir: root.to_owned(),
            overlay_dist: root.join("overlay"),
            preferred_port: None,
            voice: live_quiz_studio_runtime::VoiceSelection::ClipsOnly,
        },
        StudioMode::Simulator,
    )
    .await?;
    let endpoint = format!("http://{}", runtime.address());
    let token = runtime.control_token().expose();
    let client = reqwest::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(5))
        .build()?;
    let run = |payload| submit(&client, &endpoint, token, payload);
    let session = "studio-simulator-round-trip";
    let round = "studio-simulator-round";
    run(start_session(session)).await?;
    run(command(round, "prepare_round", Some(session), json!({}))).await?;
    run(command(
        "studio-sim-start",
        "start_round",
        Some(session),
        json!({"round_id": round}),
    ))
    .await?;

    let sink = HttpSink::new(&endpoint, token.to_owned())?;
    timeout(Duration::from_secs(10), wait_for_answers(&sink)).await??;
    let right = comment("studio-sim-right", "studio-right-viewer", " lighter ");
    let wrong = comment("studio-sim-wrong", "studio-wrong-viewer", "MATCH");
    let fixture = root.join("round.jsonl");
    std::fs::write(&fixture, to_jsonl(&[right.clone(), right, wrong]))?;
    let mut simulator = Command::new(env!("CARGO_BIN_EXE_live-quiz-event-simulator"));
    #[cfg(windows)]
    simulator.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    let output = timeout(
        Duration::from_secs(10),
        simulator
            .kill_on_drop(true)
            .arg("send")
            .arg(&endpoint)
            .arg(&fixture)
            .arg("fast")
            .env(TOKEN_ENV, token)
            .stdin(Stdio::null())
            .output(),
    )
    .await??;
    assert!(
        output.status.success(),
        "Simulator CLI exited with {}",
        output.status
    );
    let summary = String::from_utf8(output.stdout)?;
    assert!(summary.lines().any(|line| line == "sent 3"));
    assert!(
        summary
            .lines()
            .any(|line| line.trim() == "accepted/answer_buffered: 2")
    );
    assert!(
        summary
            .lines()
            .any(|line| line.trim() == "duplicate/duplicate_event: 1")
    );

    run(command(
        "studio-sim-close",
        "close_round",
        Some(session),
        json!({"round_id": round}),
    ))
    .await?;
    let database_path = profile.join("local.sqlite");
    wait_for_round_result(database_path.clone(), round).await?;
    runtime.shutdown().await?;
    let (engine, _) = SessionEngine::restore(LocalDatabase::open(database_path)?)?;
    let snapshot = engine
        .snapshot()
        .ok_or("missing restored simulator session")?;
    assert_eq!(snapshot.session_id().as_str(), session);
    let scored: Vec<_> = snapshot
        .leaderboard()
        .participants
        .iter()
        .filter(|participant| participant.total_score.get() > 0)
        .collect();
    assert_eq!(scored.len(), 1);
    assert_eq!(
        scored[0].participant.key().user_id.as_str(),
        "studio-right-viewer"
    );
    assert_eq!(scored[0].correct_answers_count.get(), 1);
    assert!(!root.join("local.sqlite").exists());
    Ok(())
}

async fn wait_for_round_result(database_path: PathBuf, round: &'static str) -> TestResult {
    let committed = tokio::task::spawn_blocking(move || {
        let connection = rusqlite::Connection::open_with_flags(
            database_path,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
        )?;
        connection.busy_timeout(Duration::from_millis(250))?;
        let mut check =
            connection.prepare("SELECT EXISTS(SELECT 1 FROM round_results WHERE round_id=?1)")?;
        let until = Instant::now() + Duration::from_secs(5);
        while Instant::now() < until {
            if check.query_row([round], |row| row.get::<_, bool>(0))? {
                return Ok::<_, rusqlite::Error>(true);
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        Ok(false)
    })
    .await??;
    if !committed {
        return Err("the Engine did not settle the round after closing answers".into());
    }
    Ok(())
}

async fn submit(
    client: &reqwest::Client,
    endpoint: &str,
    token: &str,
    payload: Value,
) -> TestResult {
    let response = client
        .post(format!("{endpoint}/control/commands"))
        .bearer_auth(token)
        .header("Content-Type", "application/json")
        .body(payload.to_string())
        .send()
        .await?
        .error_for_status()?;
    let receipt: Value = serde_json::from_str(&response.text().await?)?;
    assert_eq!(
        receipt["outcome"], "accepted",
        "command {}",
        payload["command_type"]
    );
    Ok(())
}

async fn wait_for_answers(sink: &HttpSink) -> TestResult {
    for attempt in 0..400 {
        let event = comment(&format!("probe-{attempt}"), "studio-probe", "wrong");
        if sink.send(&event.event).await?.code.as_deref() == Some("answer_buffered") {
            return Ok(());
        }
        sleep(Duration::from_millis(25)).await;
    }
    Err("the answer window did not open".into())
}

fn comment(id: &str, user: &str, text: &str) -> TimedEvent {
    TimedEvent {
        offset_ms: 0,
        event: json!({
            "schema_version": 1,
            "platform": "simulator",
            "room_id": "sim-room-1",
            "event_id": id,
            "event_type": "comment",
            "user": { "platform_user_id": user, "display_name": user },
            "content": { "text": text },
            "occurred_at": "2026-11-14T12:00:00.000Z",
            "local_received_at_monotonic_ms": 0,
        }),
    }
}
