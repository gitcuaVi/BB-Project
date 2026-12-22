use super::stream::{Cursor, HISTORY_DELTAS, StateStream};
use super::view::{GameView, derive_effects};
use super::ws::{ClientMessage, parse_client_message};
use crate::commands::RuntimeClock;
use serde_json::{Value, json};
use std::{path::PathBuf, sync::Arc};
type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

struct FixedClock;
impl RuntimeClock for FixedClock {
    fn monotonic_ms(&self) -> u64 {
        5_000
    }
    fn unix_millis(&self) -> u64 {
        1_794_657_600_000
    }
}

fn stream() -> StateStream {
    StateStream::with_id("stream-test".into(), Arc::new(FixedClock))
}

fn round(id: &str, state: &str, result: Option<Value>) -> Value {
    let mut round = json!({"round_id": id, "round_state": state});
    if let Some(result) = result {
        round["result"] = result;
    }
    round
}

fn view(round: Value) -> GameView {
    GameView {
        session: json!({"session_id": "session-1"}),
        round,
        ..GameView::empty()
    }
}

fn parse(message: &str) -> TestResult<Value> {
    Ok(serde_json::from_str(message)?)
}

#[test]
fn announcing_watch_follows_the_round_state_and_clears_when_the_round_goes_away() {
    let stream = stream();
    let watcher = stream.announcing();
    assert!(!*watcher.borrow());
    for (state, expected) in [
        ("accepting_answers", false),
        ("announcing", true),
        ("showing_result", false),
        ("announcing", true),
    ] {
        stream.publish(view(round("round-1", state, None)));
        assert_eq!(*watcher.borrow(), expected, "{state}");
    }
    // The session ends or the round is cleared while the voice is still announcing.
    stream.publish(GameView::empty());
    assert!(!*watcher.borrow());
}

#[test]
fn announcing_watch_only_wakes_watchers_on_a_real_change() {
    let stream = stream();
    let mut watcher = stream.announcing();
    stream.publish(view(round("round-1", "announcing", None)));
    assert!(watcher.has_changed().unwrap_or(false));
    watcher.mark_unchanged();
    stream.publish(view(round(
        "round-1",
        "announcing",
        Some(json!({"answer": "x"})),
    )));
    assert!(!watcher.has_changed().unwrap_or(true));
}

#[test]
fn publish_emits_one_sequenced_delta_per_changed_entity_and_nothing_when_unchanged() -> TestResult {
    let stream = stream();
    assert_eq!(stream.publish(view(Value::Null)), 1); // session_updated
    assert_eq!(stream.publish(view(Value::Null)), 0);
    let (initial, mut live) = stream.subscribe(None);
    let snapshot = parse(&initial[0])?;
    assert_eq!(snapshot["message_type"], "snapshot");
    assert_eq!(snapshot["sequence_number"], 1);
    assert_eq!(snapshot["snapshot_version"], 1);
    assert_eq!(snapshot["generated_at"], "2026-11-14T12:00:00.000Z");
    assert_eq!(snapshot["server_monotonic_ms"], 5_000);
    // preparing → countdown: round_updated + effect round_started.
    stream.publish(view(round("round-1", "preparing", None)));
    stream.publish(view(round("round-1", "countdown", None)));
    let types: Vec<Value> = (0..3)
        .map(|_| {
            live.try_recv()
                .map_err(|e| e.to_string())
                .and_then(|m| serde_json::from_str::<Value>(&m).map_err(|e| e.to_string()))
        })
        .collect::<Result<_, _>>()?;
    assert_eq!(
        types
            .iter()
            .map(|m| (m["sequence_number"].clone(), m["delta_type"].clone()))
            .collect::<Vec<_>>(),
        vec![
            (json!(2), json!("round_updated")),
            (json!(3), json!("round_updated")),
            (json!(4), json!("effect_triggered")),
        ]
    );
    assert_eq!(
        types[2]["payload"]["effect"]["effect_id"],
        "round-1:round_started"
    );
    Ok(())
}

#[test]
fn connector_health_is_a_delta_for_live_clients_and_part_of_every_snapshot() -> TestResult {
    use live_quiz_connector_core::ConnectorHealth;
    use live_quiz_domain::Platform;
    let stream = stream();
    let (_, mut live) = stream.subscribe(None);

    assert!(stream.set_connector(Platform::Youtube, ConnectorHealth::Reconnecting, None));
    let delta = parse(&live.try_recv()?)?;
    assert_eq!(delta["delta_type"], "connector_status_updated");
    assert_eq!(delta["sequence_number"], 1);
    assert_eq!(
        delta["payload"]["connector"],
        json!({"platform": "youtube", "status": "reconnecting"})
    );

    // Same health again changes nothing and sends nothing.
    assert!(!stream.set_connector(Platform::Youtube, ConnectorHealth::Reconnecting, None));
    assert!(live.try_recv().is_err());

    assert!(stream.set_connector(
        Platform::Youtube,
        ConnectorHealth::Unauthorized,
        Some("auth_failed")
    ));
    let snapshot = parse(&stream.current_snapshot())?;
    assert_eq!(
        snapshot["connectors"],
        json!([{"platform": "youtube", "status": "unauthorized", "error_code": "auth_failed"}])
    );
    assert_eq!(snapshot["sequence_number"], 2);
    Ok(())
}

#[test]
fn each_platform_keeps_its_own_health_in_platform_order() {
    use live_quiz_connector_core::ConnectorHealth;
    use live_quiz_domain::Platform;
    let stream = stream();
    stream.set_connector(Platform::Tiktok, ConnectorHealth::Connected, None);
    stream.set_connector(Platform::Youtube, ConnectorHealth::Degraded, None);
    stream.set_connector(Platform::Tiktok, ConnectorHealth::Disconnected, None);
    let health: Vec<_> = stream
        .connectors()
        .into_iter()
        .map(|connector| (connector.platform, connector.status))
        .collect();
    assert_eq!(
        health,
        vec![
            (Platform::Youtube, "degraded"),
            (Platform::Tiktok, "disconnected"),
        ]
    );
}

#[test]
fn an_error_code_outside_the_contract_pattern_never_reaches_clients() -> TestResult {
    use live_quiz_connector_core::ConnectorHealth;
    use live_quiz_domain::Platform;
    let stream = stream();
    for code in [
        "Bad Code",
        "1starts_with_digit",
        "",
        "token=abc123",
        &"a".repeat(65),
    ] {
        stream.set_connector(Platform::Youtube, ConnectorHealth::Degraded, Some(code));
        let snapshot = parse(&stream.current_snapshot())?;
        assert_eq!(
            snapshot["connectors"],
            json!([{"platform": "youtube", "status": "degraded"}]),
            "{code:?}"
        );
    }
    Ok(())
}

#[test]
fn hello_replays_missing_deltas_or_falls_back_to_snapshot() -> TestResult {
    let stream = stream();
    for state in ["preparing", "countdown", "accepting_answers"] {
        stream.publish(view(round("round-1", state, None)));
    }
    // session(1), preparing(2), countdown(3), round_started(4), accepting(5).
    let cursor = |stream_id: &str, last_applied| Cursor {
        stream_id: stream_id.into(),
        last_applied,
    };
    let (replayed, _) = stream.subscribe(Some(&cursor("stream-test", 2)));
    let sequences: Vec<Value> = replayed
        .iter()
        .map(|m| parse(m).map(|v| v["sequence_number"].clone()))
        .collect::<Result<_, _>>()?;
    assert_eq!(sequences, vec![json!(3), json!(4), json!(5)]);
    assert!(
        stream
            .subscribe(Some(&cursor("stream-test", 5)))
            .0
            .is_empty()
    );
    for stale in [cursor("stream-old", 2), cursor("stream-test", 99)] {
        let (initial, _) = stream.subscribe(Some(&stale));
        assert_eq!(parse(&initial[0])?["message_type"], "snapshot");
    }
    for index in 0..HISTORY_DELTAS {
        stream.publish(GameView {
            session: json!({"session_id": format!("s-{index}")}),
            ..GameView::empty()
        });
    }
    let (evicted, _) = stream.subscribe(Some(&cursor("stream-test", 2)));
    assert_eq!(parse(&evicted[0])?["message_type"], "snapshot");
    Ok(())
}

#[test]
fn effects_fire_once_on_state_entry_with_stable_ids() {
    let winner = json!({"winner": {"participant": {"platform": "simulator", "platform_user_id": "u1", "display_name": "A"}}});
    let no_winner = json!({"winner": null});
    let cases = [
        (
            round("r", "preparing", None),
            round("r", "countdown", None),
            vec!["r:round_started"],
        ),
        (
            round("r", "countdown", None),
            round("r", "countdown", None),
            vec![],
        ),
        (
            round("r", "accepting_answers", None),
            round("r", "scoring", None),
            vec!["r:time_up"],
        ),
        (
            round("r", "accepting_answers", None),
            round("r", "announcing", Some(winner.clone())),
            vec!["r:time_up", "r:winner_revealed"],
        ),
        (
            round("r", "scoring", None),
            round("r", "announcing", Some(no_winner)),
            vec![],
        ),
        (
            round("r", "announcing", Some(winner.clone())),
            round("r", "showing_result", Some(winner)),
            vec![],
        ),
        (
            round("old", "accepting_answers", None),
            round("r", "preparing", None),
            vec![],
        ),
    ];
    for (before, after, expected) in cases {
        let ids: Vec<String> = derive_effects(&view(before.clone()), &view(after.clone()))
            .iter()
            .filter_map(|e| e["effect_id"].as_str().map(str::to_owned))
            .collect();
        assert_eq!(ids, expected, "{before} -> {after}");
    }
}

#[test]
fn client_messages_match_every_contract_fixture() -> TestResult {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../contracts/fixtures/state-sync-client-message");
    for (validity, expected) in [("valid", true), ("invalid", false)] {
        for entry in std::fs::read_dir(root.join(validity))? {
            let path = entry?.path();
            let fixture: Value = serde_json::from_slice(&std::fs::read(&path)?)?;
            let parsed = parse_client_message(&fixture["message"].to_string());
            assert_eq!(parsed.is_some(), expected, "{}", path.display());
        }
    }
    assert_eq!(
        parse_client_message(r#"{"schema_version":1,"message_type":"hello"}"#),
        Some(ClientMessage::Hello(None))
    );
    for invalid in [
        r#"{"schema_version":1,"message_type":"hello","last_stream_id":null,"last_applied_sequence_number":null}"#,
        r#"{"schema_version":1,"message_type":"hello","last_stream_id":"s","last_applied_sequence_number":9007199254740992}"#,
        r#"{"schema_version":1,"message_type":"resync_request","resync_reason":"apply_failed"}"#,
    ] {
        assert_eq!(parse_client_message(invalid), None, "{invalid}");
    }
    Ok(())
}
