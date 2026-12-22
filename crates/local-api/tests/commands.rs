//! Command API qua HTTP thật với Engine + SQLite thật và clock điều khiển tay.
mod support;
use live_quiz_local_api::*;
use serde_json::json;
use support::*;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
    sync::oneshot,
};

#[tokio::test]
async fn session_and_round_commands_follow_contract_with_duplicates_and_error_codes() -> TestResult
{
    let directory = tempfile::tempdir()?;
    let harness = Harness::start(directory.path()).await?;

    let started = harness.command(start_session("session-1")).await?;
    assert_eq!(started["outcome"], "accepted");
    assert_eq!(started["effect"]["session_id"], "session-1");
    assert_eq!(
        started["effect"]["resulting_state"],
        state("active", "idle")
    );
    assert_eq!(started["processed_at"], "2026-11-14T12:00:00.000Z");

    // Retry sau khi clock đổi vẫn trả nguyên kết quả gốc.
    harness.clock.advance(1000);
    let retried = harness.command(start_session("session-1")).await?;
    assert_eq!(retried["outcome"], "duplicate");
    assert_eq!(retried["original_outcome"], "accepted");
    assert_eq!(retried["processed_at"], started["processed_at"]);
    assert_eq!(retried["effect"], started["effect"]);

    let mut changed = start_session("session-1");
    changed["payload"]["game_pack_version"] = json!("2.0.0");
    let conflict = harness.command(changed).await?;
    assert_eq!(conflict["error"]["code"], "command_id_conflict");
    let in_use = harness.command(start_session("session-2")).await?;
    assert_eq!(in_use["error"]["code"], "session_already_active");
    assert_eq!(in_use["error"]["category"], "conflict");

    let missing_question = harness
        .command(command(
            "prepare-missing",
            "prepare_round",
            Some("session-1"),
            json!({"question_id": "question-unknown"}),
        ))
        .await?;
    assert_eq!(missing_question["error"]["code"], "question_not_found");

    let mut prepare = command("round-1", "prepare_round", Some("session-1"), json!({}));
    prepare["expected_state"] = state("active", "idle");
    let prepared = harness.command(prepare).await?;
    assert_eq!(prepared["effect"]["round_id"], "round-1");
    assert_eq!(
        prepared["effect"]["resulting_state"],
        state("active", "preparing")
    );

    let pause = harness
        .command(command(
            "pause-mid-round",
            "pause_session",
            Some("session-1"),
            json!({}),
        ))
        .await?;
    assert_eq!(pause["error"]["code"], "invalid_transition");
    assert_eq!(pause["error"]["actual_state"], state("active", "preparing"));
    // Rejection được cache: retry trả duplicate của rejected.
    let pause_retry = harness
        .command(command(
            "pause-mid-round",
            "pause_session",
            Some("session-1"),
            json!({}),
        ))
        .await?;
    assert_eq!(pause_retry["outcome"], "duplicate");
    assert_eq!(pause_retry["original_outcome"], "rejected");
    assert_eq!(pause_retry["error"], pause["error"]);

    let mut stale = command(
        "resume-stale",
        "resume_session",
        Some("session-1"),
        json!({}),
    );
    stale["expected_state"] = state("paused", "idle");
    let mismatch = harness.command(stale).await?;
    assert_eq!(mismatch["error"]["code"], "expected_state_mismatch");
    assert_eq!(
        mismatch["error"]["actual_state"],
        state("active", "preparing")
    );

    let wrong_round = harness
        .command(command(
            "start-wrong",
            "start_round",
            Some("session-1"),
            json!({"round_id": "round-other"}),
        ))
        .await?;
    assert_eq!(wrong_round["error"]["code"], "round_mismatch");
    let wrong_session = harness
        .command(command(
            "pause-other",
            "pause_session",
            Some("session-x"),
            json!({}),
        ))
        .await?;
    assert_eq!(wrong_session["error"]["code"], "session_not_found");

    let round_target = json!({"round_id": "round-1"});
    let countdown = harness
        .command(command(
            "start-1",
            "start_round",
            Some("session-1"),
            round_target.clone(),
        ))
        .await?;
    assert_eq!(
        countdown["effect"]["resulting_state"],
        state("active", "countdown")
    );
    // Worker poll mở cửa sổ đáp án sau countdown 3 giây theo clock inject.
    harness.clock.advance(3_100);
    let closed = harness
        .until_accepted("close", |id| {
            command(id, "close_round", Some("session-1"), round_target.clone())
        })
        .await?;
    assert_eq!(
        closed["effect"]["resulting_state"],
        state("active", "scoring")
    );
    let replay = harness
        .command(command(
            "replay-1",
            "replay_voice",
            Some("session-1"),
            round_target.clone(),
        ))
        .await?;
    assert_eq!(replay["error"]["code"], "voice_unavailable");
    assert_eq!(replay["error"]["category"], "unavailable");
    // Scoring → announcing → voice timeout (15 giây) → showing_result, rồi mới complete được.
    harness.expire_announcement().await?;
    let completed = harness
        .until_accepted("complete", |id| {
            command(id, "complete_session", Some("session-1"), json!({}))
        })
        .await?;
    assert_eq!(
        completed["effect"]["resulting_state"],
        state("completed", "idle")
    );

    let engine = harness.shutdown().await?;
    assert!(engine.snapshot().is_some_and(|s| s.state().is_terminal()));
    Ok(())
}

#[tokio::test]
async fn transport_auth_validation_and_exhausted_questions() -> TestResult {
    let directory = tempfile::tempdir()?;
    let harness = Harness::start(directory.path()).await?;
    let body = serde_json::to_vec(&start_session("session-1"))?;
    assert_eq!(
        harness.post("wrong", "application/json", &body).await?.0,
        "401"
    );
    assert_eq!(
        harness
            .post(&harness.overlay, "application/json", &body)
            .await?
            .0,
        "403"
    );
    assert_eq!(
        harness.post(&harness.control, "text/plain", &body).await?.0,
        "415"
    );
    assert_eq!(
        harness
            .post(
                &harness.control,
                "application/json",
                &vec![b' '; 16 * 1024 + 1]
            )
            .await?
            .0,
        "413"
    );
    assert_eq!(
        harness
            .post(&harness.control, "application/json", b"{")
            .await?
            .0,
        "400"
    );
    let mut future = start_session("future");
    future["schema_version"] = json!(2);
    let unsupported = harness.command(future).await?;
    assert_eq!(unsupported["error"]["code"], "unsupported_schema_version");
    let mut overlay_actor = start_session("overlay-actor");
    overlay_actor["actor"]["role"] = json!("overlay");
    assert_eq!(
        harness.command(overlay_actor).await?["error"]["code"],
        "invalid_command"
    );

    let unavailable = harness
        .command(command(
            "missing-pack",
            "start_session",
            None,
            json!({"game_pack_id": "pack-404", "game_pack_version": "1.0.0"}),
        ))
        .await?;
    assert_eq!(unavailable["error"]["code"], "game_pack_unavailable");
    let no_session = harness
        .command(command(
            "pause-none",
            "pause_session",
            Some("session-1"),
            json!({}),
        ))
        .await?;
    assert_eq!(no_session["error"]["code"], "session_not_found");

    harness.command(start_session("session-1")).await?;
    for round in ["round-1", "round-2"] {
        let prepared = harness
            .command(command(
                round,
                "prepare_round",
                Some("session-1"),
                json!({}),
            ))
            .await?;
        assert_eq!(prepared["outcome"], "accepted", "{prepared}");
        let skipped = harness
            .command(command(
                &format!("skip-{round}"),
                "skip_round",
                Some("session-1"),
                json!({"round_id": round}),
            ))
            .await?;
        assert_eq!(
            skipped["effect"]["resulting_state"],
            state("active", "idle")
        );
    }
    let exhausted = harness
        .command(command(
            "round-3",
            "prepare_round",
            Some("session-1"),
            json!({}),
        ))
        .await?;
    assert_eq!(exhausted["error"]["code"], "no_remaining_questions");
    harness.shutdown().await?;
    Ok(())
}

#[tokio::test]
async fn command_route_fails_closed_without_engine() -> TestResult {
    let directory = tempfile::tempdir()?;
    let overlay_root = directory.path().join("overlay");
    std::fs::create_dir_all(&overlay_root)?;
    std::fs::write(
        overlay_root.join("index.html"),
        format!("<meta http-equiv=\"Content-Security-Policy\" content=\"{OVERLAY_CSP}\">"),
    )?;
    let server = BoundServer::bind(BootstrapConfig {
        lock_path: directory.path().join("server.lock"),
        preferred_port: None,
        overlay: OverlayAssets::load(&overlay_root)?,
        services: Default::default(),
    })
    .await?;
    let address = server.address();
    let (stop, receiver) = oneshot::channel();
    let serving = tokio::spawn(server.serve(async {
        let _ = receiver.await;
    }));
    for (method, path) in [
        ("POST", "/control/commands"),
        ("GET", "/control/voice-mute"),
        ("POST", "/control/voice-mute"),
    ] {
        let mut stream = TcpStream::connect(address).await?;
        stream
        .write_all(
            format!("{method} {path} HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\nContent-Length: 0\r\n\r\n")
                .as_bytes(),
        )
        .await?;
        let mut response = String::new();
        stream.read_to_string(&mut response).await?;
        assert!(response.starts_with("HTTP/1.1 503"), "{response}");
    }
    stop.send(()).map_err(|_| "shutdown")?;
    serving.await??;
    Ok(())
}
