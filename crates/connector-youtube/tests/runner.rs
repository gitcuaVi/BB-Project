//! The live chat run loop against a scripted transport. Time is simulated: `ScriptedEnv` records
//! every wait instead of sleeping, so pacing, backoff and quota handling are deterministic.

use live_quiz_connector_core::{
    BackoffPolicy, ConnectorErrorCode, ConnectorHealth, InboundBatch, LiveReference, ResumeCursor,
};
use live_quiz_connector_youtube::runner::{
    EventSink, QUOTA_RETRY_MS, RunnerEnv, SINK_BUSY_RETRY_MS, SinkError, StopReason, poll_delay_ms,
    run_live_chat,
};
use live_quiz_connector_youtube::{ChatTransport, TransportError, YouTubeConnector};
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::future::Future;
use std::sync::{Arc, Mutex};

type TestResult = Result<(), Box<dyn std::error::Error>>;
type Scripted = VecDeque<Result<Value, TransportError>>;

struct ScriptedTransport {
    script: Scripted,
    requested: Arc<Mutex<Vec<Option<String>>>>,
}

impl ChatTransport for ScriptedTransport {
    fn fetch(
        &mut self,
        _live_chat_id: &str,
        page_token: Option<&str>,
    ) -> impl Future<Output = Result<Value, TransportError>> + Send {
        if let Ok(mut requested) = self.requested.lock() {
            requested.push(page_token.map(str::to_owned));
        }
        let next = self.script.pop_front().unwrap_or(Err(TransportError {
            status: Some(404),
            reason: Some("liveChatNotFound".to_owned()),
            retry_after_ms: None,
        }));
        std::future::ready(next)
    }
}

#[derive(Default)]
struct ScriptedEnv {
    waits: Vec<u64>,
    /// The wait with this index (0-based) answers "stop".
    cancel_on_wait: Option<usize>,
}

impl RunnerEnv for ScriptedEnv {
    fn wait(&mut self, delay_ms: u64) -> impl Future<Output = bool> + Send {
        let keep_going = self.cancel_on_wait != Some(self.waits.len());
        self.waits.push(delay_ms);
        std::future::ready(keep_going)
    }

    fn jitter_sample(&mut self) -> u64 {
        0
    }
}

#[derive(Default)]
struct RecordingSink {
    delivered: Vec<Vec<String>>,
    committed: Vec<String>,
    health: Vec<(ConnectorHealth, Option<ConnectorErrorCode>)>,
    /// Delivery number (0-based) that fails for good.
    fail_delivery: Option<usize>,
    /// Attempt number (0-based) that answers "Engine busy"; the next attempt succeeds.
    busy_on_attempt: Option<usize>,
    attempts: usize,
}

impl EventSink for RecordingSink {
    fn deliver(
        &mut self,
        batch: &InboundBatch,
    ) -> impl Future<Output = Result<(), SinkError>> + Send {
        let attempt = self.attempts;
        self.attempts += 1;
        let result = if self.busy_on_attempt == Some(attempt) {
            Err(SinkError::Busy)
        } else if self.fail_delivery == Some(self.delivered.len()) {
            Err(SinkError::Closed)
        } else {
            self.delivered
                .push(batch.events.iter().map(|e| e.event_id.clone()).collect());
            Ok(())
        };
        std::future::ready(result)
    }

    fn commit_cursor(&mut self, cursor: &ResumeCursor) {
        self.committed.push(cursor.as_str().to_owned());
    }

    fn health_changed(&mut self, health: ConnectorHealth, error: Option<ConnectorErrorCode>) {
        self.health.push((health, error));
    }
}

fn message(id: &str) -> Value {
    json!({
        "kind": "youtube#liveChatMessage",
        "id": id,
        "snippet": {
            "type": "textMessageEvent",
            "liveChatId": "chat-1",
            "authorChannelId": "UC-lan",
            "publishedAt": "2026-12-16T10:00:00.000Z",
            "hasDisplayContent": true,
            "displayMessage": "Hà Nội",
            "textMessageDetails": { "messageText": "Hà Nội" }
        },
        "authorDetails": { "channelId": "UC-lan", "displayName": "Lan" }
    })
}

fn page(next: &str, interval: u64, ids: &[&str], ended: bool) -> Result<Value, TransportError> {
    let mut page = json!({
        "kind": "youtube#liveChatMessageListResponse",
        "nextPageToken": next,
        "pollingIntervalMillis": interval,
        "items": ids.iter().map(|id| message(id)).collect::<Vec<_>>()
    });
    if ended {
        page["offlineAt"] = json!("2026-12-16T11:00:00.000Z");
    }
    Ok(page)
}

fn failure(
    status: Option<u16>,
    reason: Option<&str>,
    retry_after_ms: Option<u64>,
) -> TransportError {
    TransportError {
        status,
        reason: reason.map(str::to_owned),
        retry_after_ms,
    }
}

struct Run {
    stop: StopReason,
    env: ScriptedEnv,
    sink: RecordingSink,
    requested: Vec<Option<String>>,
}

fn run(
    script: Vec<Result<Value, TransportError>>,
    resume: Option<&str>,
    env: ScriptedEnv,
    sink: RecordingSink,
) -> Result<Run, Box<dyn std::error::Error>> {
    let requested = Arc::new(Mutex::new(Vec::new()));
    let mut connector = YouTubeConnector::new(ScriptedTransport {
        script: script.into(),
        requested: Arc::clone(&requested),
    });
    let live = LiveReference::new("chat-1")?;
    let resume = resume.map(ResumeCursor::new).transpose()?;
    let (mut env, mut sink) = (env, sink);
    let future = run_live_chat(
        &mut connector,
        &live,
        resume,
        BackoffPolicy::default(),
        &mut env,
        &mut sink,
    );
    let stop = block_on(future);
    let requested = requested.lock().map_err(|_| "poisoned")?.clone();
    Ok(Run {
        stop,
        env,
        sink,
        requested,
    })
}

fn block_on<F: Future>(future: F) -> F::Output {
    use std::pin::pin;
    use std::task::{Context, Poll, Waker};
    let mut future = pin!(future);
    let mut context = Context::from_waker(Waker::noop());
    loop {
        if let Poll::Ready(output) = future.as_mut().poll(&mut context) {
            return output;
        }
    }
}

#[test]
fn reads_at_the_pace_youtube_asks_and_commits_each_page_after_delivery() -> TestResult {
    let result = run(
        vec![
            page("t1", 2_000, &["m1"], false),
            page("t2", 7_000, &["m2", "m3"], false),
            page("t3", 1_000, &["m4"], true),
        ],
        None,
        ScriptedEnv::default(),
        RecordingSink::default(),
    )?;

    assert_eq!(result.stop, StopReason::LiveEnded);
    assert_eq!(
        result.sink.delivered,
        [vec!["m1"], vec!["m2", "m3"], vec!["m4"]]
    );
    assert_eq!(result.sink.committed, ["t1", "t2", "t3"]);
    assert_eq!(
        result.env.waits,
        [3_000, 7_000],
        "no wait after the last page; 2s from YouTube is raised to the 3s floor"
    );
    assert_eq!(
        result.requested,
        [None, Some("t1".to_owned()), Some("t2".to_owned())]
    );
    assert_eq!(
        result.sink.health.first(),
        Some(&(ConnectorHealth::Connected, None))
    );
    assert_eq!(
        result.sink.health.last(),
        Some(&(ConnectorHealth::Disconnected, None))
    );
    Ok(())
}

#[test]
fn a_network_error_reconnects_from_the_committed_cursor_without_gaps_or_repeats() -> TestResult {
    let result = run(
        vec![
            page("t1", 2_000, &["m1"], false),
            Err(failure(None, None, None)),
            Err(failure(Some(503), None, None)),
            page("t2", 2_000, &["m2"], true),
        ],
        None,
        ScriptedEnv::default(),
        RecordingSink::default(),
    )?;

    assert_eq!(result.stop, StopReason::LiveEnded);
    assert_eq!(result.sink.delivered, [vec!["m1"], vec!["m2"]]);
    assert_eq!(result.sink.committed, ["t1", "t2"]);
    assert_eq!(
        result.env.waits,
        [3_000, 500, 1_000],
        "poll, then backoff 0.5s and 1s"
    );
    assert_eq!(
        result.requested,
        [
            None,
            Some("t1".to_owned()),
            Some("t1".to_owned()),
            Some("t1".to_owned())
        ]
    );
    let reconnecting = (
        ConnectorHealth::Reconnecting,
        Some(ConnectorErrorCode::NetworkUnavailable),
    );
    assert!(result.sink.health.contains(&reconnecting));
    assert_eq!(
        result
            .sink
            .health
            .iter()
            .filter(|h| **h == reconnecting)
            .count(),
        1,
        "the same problem is reported once, not on every retry"
    );
    Ok(())
}

#[test]
fn backoff_resets_after_a_good_page() -> TestResult {
    let result = run(
        vec![
            Err(failure(None, None, None)),
            Err(failure(None, None, None)),
            page("t1", 2_000, &["m1"], false),
            Err(failure(None, None, None)),
            page("t2", 2_000, &["m2"], true),
        ],
        None,
        ScriptedEnv::default(),
        RecordingSink::default(),
    )?;
    assert_eq!(result.env.waits, [500, 1_000, 3_000, 500]);
    Ok(())
}

#[test]
fn a_rejected_credential_stops_without_retrying() -> TestResult {
    let result = run(
        vec![Err(failure(Some(401), Some("authError"), None))],
        None,
        ScriptedEnv::default(),
        RecordingSink::default(),
    )?;
    assert_eq!(
        result.stop,
        StopReason::Failed(ConnectorErrorCode::Unauthorized)
    );
    assert!(result.env.waits.is_empty());
    assert_eq!(
        result.sink.health.last(),
        Some(&(
            ConnectorHealth::Unauthorized,
            Some(ConnectorErrorCode::Unauthorized)
        ))
    );
    Ok(())
}

#[test]
fn daily_quota_exhaustion_waits_a_long_time_and_then_carries_on() -> TestResult {
    let result = run(
        vec![
            Err(failure(Some(403), Some("quotaExceeded"), None)),
            page("t1", 2_000, &["m1"], true),
        ],
        None,
        ScriptedEnv::default(),
        RecordingSink::default(),
    )?;
    assert_eq!(result.stop, StopReason::LiveEnded);
    assert_eq!(result.env.waits, [QUOTA_RETRY_MS]);
    assert_eq!(result.sink.delivered, [vec!["m1"]]);
    assert!(result.sink.health.contains(&(
        ConnectorHealth::Reconnecting,
        Some(ConnectorErrorCode::QuotaExceeded)
    )));
    Ok(())
}

#[test]
fn a_rate_limit_waits_at_least_as_long_as_youtube_asked() -> TestResult {
    let result = run(
        vec![
            Err(failure(Some(403), Some("rateLimitExceeded"), Some(20_000))),
            page("t1", 2_000, &["m1"], true),
        ],
        None,
        ScriptedEnv::default(),
        RecordingSink::default(),
    )?;
    assert_eq!(result.env.waits, [20_000]);
    Ok(())
}

#[test]
fn a_chat_that_already_ended_stops_as_ended_not_as_a_failure() -> TestResult {
    let result = run(
        vec![Err(failure(Some(403), Some("liveChatEnded"), None))],
        None,
        ScriptedEnv::default(),
        RecordingSink::default(),
    )?;
    assert_eq!(result.stop, StopReason::LiveEnded);
    assert!(result.env.waits.is_empty());
    Ok(())
}

#[test]
fn a_page_the_sink_cannot_take_stops_the_run_and_is_not_committed() -> TestResult {
    let result = run(
        vec![
            page("t1", 2_000, &["m1"], false),
            page("t2", 2_000, &["m2"], false),
            page("t3", 2_000, &["m3"], true),
        ],
        None,
        ScriptedEnv::default(),
        RecordingSink {
            fail_delivery: Some(1),
            ..RecordingSink::default()
        },
    )?;
    assert_eq!(result.stop, StopReason::SinkFailed);
    assert_eq!(result.sink.delivered, [vec!["m1"]]);
    assert_eq!(
        result.sink.committed,
        ["t1"],
        "t2 must stay uncommitted so it is read again"
    );
    Ok(())
}

#[test]
fn cancelling_while_waiting_stops_after_the_page_was_delivered_and_committed() -> TestResult {
    let result = run(
        vec![
            page("t1", 2_000, &["m1"], false),
            page("t2", 2_000, &["m2"], true),
        ],
        None,
        ScriptedEnv {
            cancel_on_wait: Some(0),
            ..ScriptedEnv::default()
        },
        RecordingSink::default(),
    )?;
    assert_eq!(result.stop, StopReason::Cancelled);
    assert_eq!(result.sink.delivered, [vec!["m1"]]);
    assert_eq!(result.sink.committed, ["t1"]);
    Ok(())
}

#[test]
fn starts_from_the_cursor_saved_by_a_previous_run() -> TestResult {
    let result = run(
        vec![page("t6", 2_000, &["m6"], true)],
        Some("t5"),
        ScriptedEnv::default(),
        RecordingSink::default(),
    )?;
    assert_eq!(result.requested, [Some("t5".to_owned())]);
    assert_eq!(result.sink.committed, ["t6"]);
    Ok(())
}

#[test]
fn an_empty_page_moves_the_cursor_without_bothering_the_engine() -> TestResult {
    let result = run(
        vec![
            page("t1", 2_000, &[], false),
            page("t2", 2_000, &["m1"], true),
        ],
        None,
        ScriptedEnv::default(),
        RecordingSink::default(),
    )?;
    assert_eq!(result.sink.delivered, [vec!["m1"]]);
    assert_eq!(result.sink.committed, ["t1", "t2"]);
    Ok(())
}

#[test]
fn a_changed_api_shape_stops_instead_of_retrying_forever() -> TestResult {
    let result = run(
        vec![Ok(json!({ "items": "not a list" }))],
        None,
        ScriptedEnv::default(),
        RecordingSink::default(),
    )?;
    assert_eq!(
        result.stop,
        StopReason::Failed(ConnectorErrorCode::PlatformChanged)
    );
    assert!(result.env.waits.is_empty());
    Ok(())
}

#[test]
fn the_pace_follows_youtube_but_stays_within_sane_limits() {
    assert_eq!(poll_delay_ms(None), 5_000);
    assert_eq!(poll_delay_ms(Some(8_000)), 8_000);
    assert_eq!(
        poll_delay_ms(Some(2_000)),
        3_000,
        "faster than 3s would burn the daily quota"
    );
    assert_eq!(poll_delay_ms(Some(10)), 3_000);
    assert_eq!(poll_delay_ms(Some(u64::MAX)), 60_000);
}

#[test]
fn an_engine_that_is_busy_gets_the_same_page_again_without_losing_or_repeating_events() -> TestResult
{
    let result = run(
        vec![
            page("t1", 4_000, &["m1", "m2"], false),
            page("t1", 4_000, &["m1", "m2"], false),
            page("t2", 4_000, &["m3"], true),
        ],
        None,
        ScriptedEnv::default(),
        RecordingSink {
            busy_on_attempt: Some(0),
            ..RecordingSink::default()
        },
    )?;
    assert_eq!(result.stop, StopReason::LiveEnded);
    assert_eq!(result.sink.delivered, [vec!["m1", "m2"], vec!["m3"]]);
    assert_eq!(result.sink.committed, ["t1", "t2"]);
    assert_eq!(
        result.requested,
        [None, None, Some("t1".to_owned())],
        "the busy page is read again from the committed cursor"
    );
    assert_eq!(result.env.waits[0], SINK_BUSY_RETRY_MS);
    Ok(())
}
