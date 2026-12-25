//! WebSocket state sync qua socket thật: mọi message server phát phải hợp lệ theo JSON Schema
//! contract, sequence liên tục, reconnect replay đúng phần thiếu.
mod support;
#[path = "state_sync/voice_mute.rs"]
mod voice_mute;
#[path = "state_sync/voice_replay.rs"]
mod voice_replay;
use futures_util::{SinkExt, StreamExt};
use jsonschema::{Draft, Registry, Validator};
use live_quiz_domain::question::MAX_DISPLAY_PATTERN_CHARS;
use live_quiz_game_engine::MAX_PACK_TITLE_CHARS;
use serde_json::{Value, json};
use std::{path::PathBuf, time::Duration};
use support::*;
use tokio_tungstenite::{
    MaybeTlsStream, WebSocketStream, connect_async,
    tungstenite::{Error as WsError, Message, http::StatusCode},
};

type Socket = WebSocketStream<MaybeTlsStream<tokio::net::TcpStream>>;

struct Schemas {
    snapshot: Validator,
    delta: Validator,
}
impl Schemas {
    fn load() -> TestResult<Self> {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../contracts/json-schema");
        let mut registry = Registry::new();
        for directory in [root.join("shared"), root.clone()] {
            for entry in std::fs::read_dir(directory)? {
                let path = entry?.path();
                if path.extension().is_some_and(|e| e == "json") {
                    let document: Value = serde_json::from_slice(&std::fs::read(&path)?)?;
                    let id = document["$id"].as_str().ok_or("schema $id")?.to_owned();
                    registry = registry.add(id, document)?;
                }
            }
        }
        let registry = registry.prepare()?;
        let compile = |name: &str| -> TestResult<Validator> {
            let document: Value = serde_json::from_slice(&std::fs::read(
                root.join(format!("{name}.v1.schema.json")),
            )?)?;
            Ok(jsonschema::options()
                .with_draft(Draft::Draft202012)
                .should_validate_formats(true)
                .with_registry(&registry)
                .build(&document)?)
        };
        Ok(Self {
            snapshot: compile("game-snapshot")?,
            delta: compile("overlay-delta")?,
        })
    }

    fn check(&self, message: &Value) {
        let validator = match message["message_type"].as_str() {
            Some("snapshot") => &self.snapshot,
            _ => &self.delta,
        };
        let errors: Vec<String> = validator
            .iter_errors(message)
            .map(|e| e.to_string())
            .collect();
        assert!(errors.is_empty(), "{message}\n{errors:#?}");
    }
}

async fn connect(harness: &Harness, path: &str, token: &str) -> Result<Socket, WsError> {
    let url = format!("ws://{}{path}?token={token}", harness.address);
    connect_async(url).await.map(|(socket, _)| socket)
}

async fn hello(socket: &mut Socket, cursor: Option<(&str, u64)>) -> TestResult {
    let mut message = json!({"schema_version": 1, "message_type": "hello"});
    if let Some((stream_id, last)) = cursor {
        message["last_stream_id"] = json!(stream_id);
        message["last_applied_sequence_number"] = json!(last);
    }
    socket.send(Message::text(message.to_string())).await?;
    Ok(())
}

/// Đọc message text kế tiếp (bỏ qua ping), validate schema.
async fn next(socket: &mut Socket, schemas: &Schemas) -> TestResult<Value> {
    loop {
        let frame = tokio::time::timeout(Duration::from_secs(5), socket.next())
            .await?
            .ok_or("socket closed")??;
        if let Message::Text(text) = frame {
            let message: Value = serde_json::from_str(text.as_str())?;
            schemas.check(&message);
            return Ok(message);
        }
    }
}

/// Đọc delta cho tới khi gặp round ở `state`; kiểm sequence tăng đúng 1.
async fn until_round_state(
    socket: &mut Socket,
    schemas: &Schemas,
    last: &mut u64,
    state: &str,
) -> TestResult<Vec<Value>> {
    let mut seen = Vec::new();
    loop {
        let message = next(socket, schemas).await?;
        let sequence = message["sequence_number"].as_u64().ok_or("sequence")?;
        assert_eq!(sequence, *last + 1, "{message}");
        *last = sequence;
        let reached = message["delta_type"] == "round_updated"
            && message["payload"]["round"]["round_state"] == state;
        seen.push(message);
        if reached {
            return Ok(seen);
        }
    }
}

#[tokio::test]
async fn overlay_follows_a_full_round_and_reconnect_replays_missing_deltas() -> TestResult {
    let schemas = Schemas::load()?;
    let directory = tempfile::tempdir()?;
    let harness = Harness::start(directory.path()).await?;
    let mut socket = connect(&harness, "/ws/overlay", &harness.overlay).await?;
    hello(&mut socket, None).await?;
    let snapshot = next(&mut socket, &schemas).await?;
    assert_eq!(snapshot["message_type"], "snapshot");
    assert_eq!(snapshot["session"], Value::Null);
    let stream_id = snapshot["stream_id"]
        .as_str()
        .ok_or("stream_id")?
        .to_owned();
    let mut last = snapshot["sequence_number"].as_u64().ok_or("sequence")?;

    harness.command(start_session("session-1")).await?;
    let started = next(&mut socket, &schemas).await?;
    assert_eq!(started["delta_type"], "session_updated");
    assert_eq!(started["payload"]["session"]["session_state"], "active");
    assert_eq!(
        started["payload"]["session"]["game_pack"]["title"],
        "Test pack"
    );
    last += 1;
    assert_eq!(started["sequence_number"], last);

    harness
        .command(command(
            "round-1",
            "prepare_round",
            Some("session-1"),
            json!({}),
        ))
        .await?;
    let prepared = until_round_state(&mut socket, &schemas, &mut last, "preparing").await?;
    let question = &prepared[prepared.len() - 1]["payload"]["round"]["question"];
    assert!(question.get("answer").is_none(), "{question}");
    let target = json!({"round_id": "round-1"});
    harness
        .command(command(
            "start-1",
            "start_round",
            Some("session-1"),
            target.clone(),
        ))
        .await?;
    let countdown = until_round_state(&mut socket, &schemas, &mut last, "countdown").await?;
    let timer = &countdown[countdown.len() - 1]["payload"]["round"]["timer"];
    assert_eq!(timer["phase"], "countdown");
    assert_eq!(timer["ends_at_monotonic_ms"], 3_000);
    let effect = next(&mut socket, &schemas).await?;
    last += 1;
    assert_eq!(
        effect["payload"]["effect"]["effect_id"],
        "round-1:round_started"
    );

    harness.clock.advance(3_100);
    let accepting =
        until_round_state(&mut socket, &schemas, &mut last, "accepting_answers").await?;
    let timer = &accepting[accepting.len() - 1]["payload"]["round"]["timer"];
    assert_eq!(timer["phase"], "accepting_answers");

    // Mất kết nối giữa vòng: các delta sau đó phải được replay khi reconnect.
    drop(socket);
    harness
        .command(command("close-1", "close_round", Some("session-1"), target))
        .await?;
    harness.expire_announcement().await?;
    harness
        .until_accepted("complete", |id| {
            command(id, "complete_session", Some("session-1"), json!({}))
        })
        .await?;
    let mut resumed = connect(&harness, "/ws/overlay", &harness.overlay).await?;
    hello(&mut resumed, Some((&stream_id, last))).await?;
    let mut types = Vec::new();
    loop {
        let message = next(&mut resumed, &schemas).await?;
        assert_eq!(message["message_type"], "delta", "{message}");
        assert_eq!(message["sequence_number"], last + 1, "{message}");
        last += 1;
        types.push(
            message["delta_type"]
                .as_str()
                .unwrap_or_default()
                .to_owned(),
        );
        if message["delta_type"] == "session_updated"
            && message["payload"]["session"]["session_state"] == "completed"
        {
            break;
        }
    }
    assert!(types.contains(&"effect_triggered".to_owned()), "{types:?}"); // time_up
    assert!(types.contains(&"round_updated".to_owned()), "{types:?}");

    // resync_request luôn nhận snapshot mới của cùng stream.
    resumed
        .send(Message::text(
            json!({"schema_version": 1, "message_type": "resync_request", "last_stream_id": stream_id,
                   "last_applied_sequence_number": last, "resync_reason": "apply_failed"})
            .to_string(),
        ))
        .await?;
    // Delta còn lại của lần publish cuối (round → null) có thể tới trước snapshot.
    let resync = loop {
        let message = next(&mut resumed, &schemas).await?;
        if message["message_type"] == "snapshot" {
            break message;
        }
        assert_eq!(message["sequence_number"], last + 1, "{message}");
        last += 1;
    };
    assert_eq!(resync["sequence_number"], last);
    assert_eq!(resync["round"], Value::Null);
    assert_eq!(resync["session"]["session_state"], "completed");
    drop(resumed);
    harness.shutdown().await?;
    Ok(())
}

/// Overlay bỏ cả message sai schema, nên tên và gợi ý dài nhất mà bộ câu hỏi được phép có phải tới
/// nơi nguyên văn và vẫn hợp lệ.
#[tokio::test]
async fn overlay_receives_the_longest_title_and_hint_a_pack_may_carry() -> TestResult {
    let schemas = Schemas::load()?;
    let directory = tempfile::tempdir()?;
    drop(seeded_database(directory.path())?);
    let pattern = "_".repeat(MAX_DISPLAY_PATTERN_CHARS);
    let title = "đ".repeat(MAX_PACK_TITLE_CHARS);
    let database = rusqlite::Connection::open(directory.path().join("local.sqlite"))?;
    database.execute(
        "UPDATE questions SET question_json=json_set(question_json,'$.display_pattern',?1)
         WHERE position=1",
        [&pattern],
    )?;
    database.execute("UPDATE game_packs SET title=?1", [&title])?;
    drop(database);
    let harness = Harness::start(directory.path()).await?;
    let mut socket = connect(&harness, "/ws/overlay", &harness.overlay).await?;
    hello(&mut socket, None).await?;
    let snapshot = next(&mut socket, &schemas).await?;
    let mut last = snapshot["sequence_number"].as_u64().ok_or("sequence")?;

    harness.command(start_session("session-1")).await?;
    let prepare = command("round-1", "prepare_round", Some("session-1"), json!({}));
    harness.command(prepare).await?;
    let prepared = until_round_state(&mut socket, &schemas, &mut last, "preparing").await?;

    let question = &prepared[prepared.len() - 1]["payload"]["round"]["question"];
    assert_eq!(question["display_pattern"], pattern);
    let mut late_socket = connect(&harness, "/ws/overlay", &harness.overlay).await?;
    hello(&mut late_socket, None).await?;
    let current = next(&mut late_socket, &schemas).await?;
    assert_eq!(current["session"]["game_pack"]["title"], title);
    drop(late_socket);
    drop(socket);
    harness.shutdown().await?;
    Ok(())
}

#[tokio::test]
async fn websocket_requires_role_token_and_valid_hello() -> TestResult {
    let schemas = Schemas::load()?;
    let directory = tempfile::tempdir()?;
    let harness = Harness::start(directory.path()).await?;
    for (path, token, status) in [
        ("/ws/overlay", "wrong", StatusCode::UNAUTHORIZED),
        (
            "/ws/overlay",
            harness.control.as_str(),
            StatusCode::FORBIDDEN,
        ),
        (
            "/ws/control",
            harness.overlay.as_str(),
            StatusCode::FORBIDDEN,
        ),
    ] {
        match connect(&harness, path, token).await {
            Err(WsError::Http(response)) => assert_eq!(response.status(), status, "{path}"),
            other => return Err(format!("{path}: expected HTTP {status}, got {other:?}").into()),
        }
    }
    // Control UI dùng cùng stream qua /ws/control.
    let mut control = connect(&harness, "/ws/control", &harness.control).await?;
    hello(&mut control, Some(("stream-from-previous-run", 7))).await?;
    let snapshot = next(&mut control, &schemas).await?;
    assert_eq!(snapshot["message_type"], "snapshot");

    let mut invalid = connect(&harness, "/ws/overlay", &harness.overlay).await?;
    invalid
        .send(Message::text(
            r#"{"schema_version":1,"message_type":"hello","resync_reason":"sequence_gap"}"#,
        ))
        .await?;
    let closed = tokio::time::timeout(Duration::from_secs(5), invalid.next()).await?;
    match closed {
        Some(Ok(Message::Close(Some(frame)))) => assert_eq!(u16::from(frame.code), 1008),
        other => return Err(format!("expected policy close, got {other:?}").into()),
    }
    drop(control);
    harness.shutdown().await?;
    Ok(())
}
