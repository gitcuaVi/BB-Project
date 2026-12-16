//! YouTube connector against fixture pages shaped like `liveChatMessageListResponse`.
//! The transport is scripted by page token, so reconnect and resume are deterministic.

use live_quiz_connector_core::conformance::{
    check_deterministic_mapping, check_resume, check_stream,
};
use live_quiz_connector_core::{
    ConnectorErrorCode, ConnectorHealth, CursorCheckpoint, InboundBatch, InboundContent,
    LiveReference, PlatformConnector, ResumeCursor,
};
use live_quiz_connector_youtube::mapping::{Mapped, Message, MessagePage, map_message};
use live_quiz_connector_youtube::{ChatTransport, TransportError, YouTubeConnector};
use live_quiz_domain::Platform;
use serde_json::Value;
use std::collections::{HashMap, VecDeque};
use std::future::Future;
use std::pin::pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Waker};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const PAGES: [(&str, &str); 3] = [
    ("", include_str!("fixtures/page-0.json")),
    ("token-1", include_str!("fixtures/page-1.json")),
    ("token-2", include_str!("fixtures/page-2.json")),
];

fn block_on<F: Future>(future: F) -> F::Output {
    let mut future = pin!(future);
    let mut context = Context::from_waker(Waker::noop());
    loop {
        if let Poll::Ready(output) = future.as_mut().poll(&mut context) {
            return output;
        }
    }
}

/// Serves fixture pages by page token. Failures are injected for a given token, once each.
#[derive(Default)]
struct ScriptedTransport {
    pages: HashMap<String, Value>,
    failures: VecDeque<(String, TransportError)>,
    /// Shared so a test can read it after the transport moves into the connector.
    requested: Arc<Mutex<Vec<Option<String>>>>,
}

impl ScriptedTransport {
    fn with_fixtures() -> Result<Self, serde_json::Error> {
        let mut pages = HashMap::new();
        for (token, json) in PAGES {
            pages.insert(token.to_owned(), serde_json::from_str(json)?);
        }
        Ok(Self {
            pages,
            ..Self::default()
        })
    }

    fn fail_once(mut self, token: &str, error: TransportError) -> Self {
        self.failures.push_back((token.to_owned(), error));
        self
    }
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
        let key = page_token.unwrap_or_default().to_owned();
        let result = if self
            .failures
            .front()
            .is_some_and(|(token, _)| *token == key)
        {
            Err(self
                .failures
                .pop_front()
                .map(|(_, error)| error)
                .unwrap_or_else(network_error))
        } else {
            self.pages.get(&key).cloned().ok_or(TransportError {
                status: Some(404),
                reason: Some("liveChatNotFound".to_owned()),
                retry_after_ms: None,
            })
        };
        std::future::ready(result)
    }
}

fn network_error() -> TransportError {
    TransportError {
        status: None,
        reason: None,
        retry_after_ms: None,
    }
}

fn live() -> Result<LiveReference, live_quiz_domain::ValidationError> {
    LiveReference::new("chat-1")
}

/// Reads until the live ends, reconnecting from the committed cursor on retryable errors,
/// the same way the Engine drives a connector.
fn drain<T: ChatTransport>(
    connector: &mut YouTubeConnector<T>,
    resume_from: Option<&ResumeCursor>,
) -> Result<Vec<InboundBatch>, Box<dyn std::error::Error>> {
    let live = live()?;
    let mut checkpoint = CursorCheckpoint::default();
    checkpoint.stage(resume_from.cloned());
    checkpoint.commit();
    block_on(connector.connect(&live, checkpoint.resume_point()))?;
    let mut batches = Vec::new();
    for _ in 0..20 {
        match block_on(connector.next_batch()) {
            Ok(batch) => {
                checkpoint.stage(batch.cursor.clone());
                batches.push(batch);
                checkpoint.commit();
            }
            Err(error) if error.code == ConnectorErrorCode::LiveEnded => return Ok(batches),
            Err(error) if error.code.is_retryable() => {
                block_on(connector.connect(&live, checkpoint.resume_point()))?;
            }
            Err(error) => return Err(error.into()),
        }
    }
    Err("connector did not report the end of the live".into())
}

fn event_ids(batches: &[InboundBatch]) -> Vec<&str> {
    batches
        .iter()
        .flat_map(|batch| batch.events.iter().map(|event| event.event_id.as_str()))
        .collect()
}

#[test]
fn full_stream_passes_the_shared_connector_conformance_checks() -> TestResult {
    let mut connector = YouTubeConnector::new(ScriptedTransport::with_fixtures()?);
    let batches = drain(&mut connector, None)?;
    assert_eq!(batches.len(), 3);
    let violations = check_stream(Platform::Youtube, connector.capabilities(), &batches);
    assert!(violations.is_empty(), "{violations:?}");
    assert_eq!(
        event_ids(&batches),
        [
            "LCC.message-1",
            "LCC.message-2",
            "LCC.message-5",
            "LCC.message-4",
            "LCC.message-6",
            "LCC.message-7",
            "LCC.message-8"
        ]
    );
    assert_eq!(connector.health(), ConnectorHealth::Disconnected);
    let diagnostics = connector.diagnostics();
    assert_eq!(diagnostics.pages_fetched, 3);
    assert_eq!(diagnostics.events_mapped, 7);
    assert_eq!(diagnostics.messages_ignored, 1);
    assert_eq!(diagnostics.suggested_poll_interval_ms, Some(2000));
    Ok(())
}

#[test]
fn identity_is_the_author_channel_not_the_display_name() -> TestResult {
    let mut connector = YouTubeConnector::new(ScriptedTransport::with_fixtures()?);
    let batches = drain(&mut connector, None)?;
    let lans: Vec<_> = batches
        .iter()
        .flat_map(|batch| &batch.events)
        .filter_map(|event| event.user.as_ref())
        .filter(|user| user.display_name == "Lan")
        .map(|user| user.platform_user_id.as_str())
        .collect();
    assert_eq!(
        lans,
        ["UC-channel-lan", "UC-channel-other-lan", "UC-channel-lan"]
    );
    Ok(())
}

#[test]
fn platform_order_and_timestamps_are_kept_when_messages_arrive_out_of_order() -> TestResult {
    let mut connector = YouTubeConnector::new(ScriptedTransport::with_fixtures()?);
    let batches = drain(&mut connector, None)?;
    let second = &batches[1].events;
    // message-5 was published after message-4 but delivered first; ordering is the Engine's job.
    assert_eq!(second[0].event_id, "LCC.message-5");
    assert_eq!(
        second[0].platform_created_at.as_deref(),
        Some("2026-12-16T10:00:05.000Z")
    );
    assert_eq!(
        second[1].platform_created_at.as_deref(),
        Some("2026-12-16T10:00:04.000Z")
    );
    Ok(())
}

#[test]
fn youtube_offset_timestamps_are_kept_as_utc_instead_of_dropped() -> TestResult {
    let page: MessagePage = serde_json::from_str(PAGES[0].1)?;
    let Mapped::Event(event) = map_message(&page.items[0]) else {
        return Err("text message was not mapped".into());
    };
    assert_eq!(
        event.platform_created_at.as_deref(),
        Some("2026-12-16T10:00:00.123456Z")
    );
    Ok(())
}

#[test]
fn a_network_drop_resumes_at_the_committed_page_without_loss_or_double_delivery() -> TestResult {
    let transport = ScriptedTransport::with_fixtures()?.fail_once("token-2", network_error());
    let requested = Arc::clone(&transport.requested);
    let mut connector = YouTubeConnector::new(transport);
    let batches = drain(&mut connector, None)?;
    assert_eq!(
        event_ids(&batches),
        event_ids(&drain(
            &mut YouTubeConnector::new(ScriptedTransport::with_fixtures()?),
            None
        )?)
    );
    let requested = requested
        .lock()
        .map_err(|_| "request log poisoned")?
        .clone();
    let token = |value: &str| Some(value.to_owned());
    // The failed page is requested again with the same token; earlier pages are not refetched.
    assert_eq!(
        requested,
        [None, token("token-1"), token("token-2"), token("token-2")]
    );
    assert_eq!(connector.diagnostics().pages_fetched, 3);
    Ok(())
}

#[test]
fn transport_error_and_malformed_page_keep_the_page_token() -> TestResult {
    let mut transport = ScriptedTransport::with_fixtures()?.fail_once(
        "token-1",
        TransportError {
            status: Some(503),
            reason: Some("backendError".to_owned()),
            retry_after_ms: None,
        },
    );
    transport.pages.insert(
        "token-2".to_owned(),
        serde_json::json!({ "items": "not a list" }),
    );
    let mut connector = YouTubeConnector::new(transport);
    block_on(connector.connect(&live()?, None))?;
    let first = block_on(connector.next_batch())?;
    assert_eq!(
        first.cursor.as_ref().map(ResumeCursor::as_str),
        Some("token-1")
    );
    let error = block_on(connector.next_batch())
        .err()
        .ok_or("expected a failure")?;
    assert_eq!(error.code, ConnectorErrorCode::NetworkUnavailable);
    assert_eq!(connector.health(), error.code.health_on_failure());
    let second = block_on(connector.next_batch())?;
    assert_eq!(
        second.cursor.as_ref().map(ResumeCursor::as_str),
        Some("token-2")
    );
    let malformed = block_on(connector.next_batch())
        .err()
        .ok_or("expected a failure")?;
    assert_eq!(malformed.code, ConnectorErrorCode::PlatformChanged);
    let again = block_on(connector.next_batch())
        .err()
        .ok_or("expected a failure")?;
    assert_eq!(again.code, ConnectorErrorCode::PlatformChanged);
    Ok(())
}

#[test]
fn resuming_from_any_committed_cursor_loses_nothing_after_it() -> TestResult {
    let full = drain(
        &mut YouTubeConnector::new(ScriptedTransport::with_fixtures()?),
        None,
    )?;
    for resume_after in 0..full.len() - 1 {
        let cursor = full[resume_after].cursor.clone();
        let resumed = drain(
            &mut YouTubeConnector::new(ScriptedTransport::with_fixtures()?),
            cursor.as_ref(),
        )?;
        let lost = check_resume(&full, resume_after, &resumed);
        assert!(lost.is_empty(), "resume after {resume_after}: {lost:?}");
        // Redelivery after a stale cursor must carry identical events so the Engine can dedup.
        let mut combined = full.clone();
        combined.extend(resumed);
        let violations = check_stream(Platform::Youtube, Default::default(), &combined)
            .into_iter()
            .filter(|violation| {
                matches!(
                    violation,
                    live_quiz_connector_core::conformance::ConformanceViolation::UnstableEventId { .. }
                )
            })
            .count();
        assert_eq!(violations, 0);
    }
    Ok(())
}

#[test]
fn mapping_is_deterministic_for_every_fixture_message() -> TestResult {
    let mut messages: Vec<Message> = Vec::new();
    for (_, json) in PAGES {
        messages.extend(serde_json::from_str::<MessagePage>(json)?.items);
    }
    let violations = check_deterministic_mapping(&messages, |message| match map_message(message) {
        Mapped::Event(event) | Mapped::ChatEnded(event) => Some(event),
        Mapped::Ignored => None,
    });
    assert!(violations.is_empty(), "{violations:?}");
    Ok(())
}

#[test]
fn ended_chat_reports_live_ended_and_does_not_fetch_again() -> TestResult {
    let mut connector = YouTubeConnector::new(ScriptedTransport::with_fixtures()?);
    drain(&mut connector, None)?;
    let error = block_on(connector.next_batch())
        .err()
        .ok_or("expected live ended")?;
    assert_eq!(error.code, ConnectorErrorCode::LiveEnded);
    let ended: Vec<_> = drain(
        &mut YouTubeConnector::new(ScriptedTransport::with_fixtures()?),
        None,
    )?
    .into_iter()
    .flat_map(|batch| batch.events)
    .filter(|event| matches!(event.content, InboundContent::ConnectorStatus { .. }))
    .map(|event| event.event_id)
    .collect();
    assert_eq!(ended, ["LCC.message-8"]);
    Ok(())
}

#[test]
fn debug_output_carries_no_chat_content_or_identifiers() -> TestResult {
    let mut connector = YouTubeConnector::new(ScriptedTransport::with_fixtures()?);
    drain(&mut connector, None)?;
    let debug = format!("{connector:?}");
    for secret in ["chat-1", "token-", "UC-channel", "Hà Nội", "Lan"] {
        assert!(!debug.contains(secret), "{secret} leaked into {debug}");
    }
    Ok(())
}

#[test]
fn youtube_errors_map_to_stable_codes_that_decide_retry_or_stop() {
    use live_quiz_connector_youtube::map_transport_error;
    let cases = [
        (None, "", ConnectorErrorCode::NetworkUnavailable),
        (
            Some(403),
            "quotaExceeded",
            ConnectorErrorCode::QuotaExceeded,
        ),
        (
            Some(403),
            "rateLimitExceeded",
            ConnectorErrorCode::RateLimited,
        ),
        (Some(429), "", ConnectorErrorCode::RateLimited),
        (Some(403), "liveChatEnded", ConnectorErrorCode::LiveEnded),
        (
            Some(404),
            "liveChatNotFound",
            ConnectorErrorCode::LiveNotFound,
        ),
        (
            Some(403),
            "liveChatDisabled",
            ConnectorErrorCode::Unsupported,
        ),
        (Some(401), "authError", ConnectorErrorCode::Unauthorized),
        (Some(400), "", ConnectorErrorCode::PlatformChanged),
        (
            Some(503),
            "backendError",
            ConnectorErrorCode::NetworkUnavailable,
        ),
    ];
    for (status, reason, expected) in cases {
        let error = map_transport_error(&TransportError {
            status,
            reason: (!reason.is_empty()).then(|| reason.to_owned()),
            retry_after_ms: Some(5_000),
        });
        assert_eq!(error.code, expected, "{status:?} {reason}");
        assert_eq!(error.retry_after_ms, Some(5_000));
    }
    assert!(ConnectorErrorCode::NetworkUnavailable.is_retryable());
    assert!(!ConnectorErrorCode::Unauthorized.is_retryable());
    assert!(!ConnectorErrorCode::LiveEnded.is_retryable());
}
