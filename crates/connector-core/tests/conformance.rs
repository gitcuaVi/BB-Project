//! Conformance suite chạy với mock connector implement `PlatformConnector` thật. Một consumer
//! generic (giống cách Engine dùng trait) chạy được với mọi connector mà không đổi code.

use live_quiz_connector_core::conformance::{
    ConformanceViolation, check_deterministic_mapping, check_resume, check_stream,
};
use live_quiz_connector_core::{
    ConnectorCapabilities, ConnectorError, ConnectorErrorCode, ConnectorHealth, CursorCheckpoint,
    InboundBatch, InboundContent, InboundEvent, InboundUser, LiveReference, PlatformConnector,
    ResumeCursor,
};
use live_quiz_domain::Platform;
use std::future::Future;
use std::pin::pin;
use std::task::{Context, Poll, Waker};

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// Executor tối thiểu cho future luôn sẵn sàng ngay (mock không có I/O).
fn block_on<F: Future>(future: F) -> F::Output {
    let mut future = pin!(future);
    let mut context = Context::from_waker(Waker::noop());
    loop {
        if let Poll::Ready(output) = future.as_mut().poll(&mut context) {
            return output;
        }
    }
}

const COMMENTS_WITH_RESUME: ConnectorCapabilities = ConnectorCapabilities {
    comments: true,
    gifts: false,
    like_batches: false,
    follows: false,
    shares: false,
    joins: false,
    subscriptions: false,
    avatars: false,
    platform_timestamps: true,
    resume: true,
};

fn comment(id: &str, user: &str, text: &str) -> InboundEvent {
    InboundEvent {
        event_id: id.to_owned(),
        room_id: "room-1".to_owned(),
        user: Some(InboundUser {
            platform_user_id: user.to_owned(),
            display_name: user.to_owned(),
            avatar_url: None,
        }),
        content: InboundContent::Comment {
            text: text.to_owned(),
        },
        platform_created_at: None,
        extensions: None,
    }
}

/// Phát lại các trang đã ghi; cursor là chỉ số trang kế tiếp. Có thể ngắt kết nối sau `fail_after` lô.
struct ScriptedConnector {
    pages: Vec<Vec<InboundEvent>>,
    position: usize,
    fail_after: Option<usize>,
    delivered: usize,
    health: ConnectorHealth,
}

impl ScriptedConnector {
    fn new(pages: Vec<Vec<InboundEvent>>, fail_after: Option<usize>) -> Self {
        Self {
            pages,
            position: 0,
            fail_after,
            delivered: 0,
            health: ConnectorHealth::Disconnected,
        }
    }
}

impl PlatformConnector for ScriptedConnector {
    fn platform(&self) -> Platform {
        Platform::Simulator
    }

    fn capabilities(&self) -> ConnectorCapabilities {
        COMMENTS_WITH_RESUME
    }

    fn health(&self) -> ConnectorHealth {
        self.health
    }

    async fn connect(
        &mut self,
        _live: &LiveReference,
        resume_from: Option<&ResumeCursor>,
    ) -> Result<(), ConnectorError> {
        self.position = match resume_from {
            Some(cursor) => cursor
                .as_str()
                .parse()
                .map_err(|_| ConnectorError::new(ConnectorErrorCode::PayloadInvalid))?,
            None => 0,
        };
        self.health = ConnectorHealth::Connected;
        Ok(())
    }

    async fn next_batch(&mut self) -> Result<InboundBatch, ConnectorError> {
        if self.fail_after == Some(self.delivered) {
            self.fail_after = None;
            self.health = ConnectorHealth::Reconnecting;
            return Err(ConnectorError::new(ConnectorErrorCode::StreamClosed));
        }
        let events = self.pages.get(self.position).cloned().unwrap_or_default();
        self.position += 1;
        self.delivered += 1;
        let cursor = ResumeCursor::new(self.position.to_string())
            .map_err(|_| ConnectorError::new(ConnectorErrorCode::Internal))?;
        Ok(InboundBatch {
            events,
            cursor: Some(cursor),
        })
    }

    async fn disconnect(&mut self) {
        self.health = ConnectorHealth::Disconnected;
    }
}

/// Consumer generic như Engine: đọc `batches` lô, reconnect từ cursor đã commit khi lỗi.
fn consume<C: PlatformConnector>(
    connector: &mut C,
    batches: usize,
) -> Result<Vec<InboundBatch>, Box<dyn std::error::Error>> {
    let live = LiveReference::new("live-1")?;
    let mut checkpoint = CursorCheckpoint::default();
    block_on(connector.connect(&live, None))?;
    let mut received = Vec::new();
    while received.len() < batches {
        match block_on(connector.next_batch()) {
            Ok(batch) => {
                checkpoint.stage(batch.cursor.clone());
                received.push(batch);
                checkpoint.commit();
            }
            Err(error) if error.code.is_retryable() => {
                block_on(connector.connect(&live, checkpoint.resume_point()))?
            }
            Err(error) => return Err(error.into()),
        }
    }
    block_on(connector.disconnect());
    Ok(received)
}

fn pages() -> Vec<Vec<InboundEvent>> {
    vec![
        vec![
            comment("m1", "u1", "lighter"),
            comment("m2", "u2", "lightr"),
        ],
        vec![comment("m3", "u3", "LIGHTER")],
        vec![],
        vec![comment("m4", "u1", "hello")],
    ]
}

#[test]
fn scripted_connector_passes_the_conformance_suite() -> TestResult {
    let mut connector = ScriptedConnector::new(pages(), None);
    let batches = consume(&mut connector, 4)?;
    assert_eq!(
        check_stream(connector.platform(), connector.capabilities(), &batches),
        []
    );
    assert_eq!(connector.health(), ConnectorHealth::Disconnected);
    Ok(())
}

#[test]
fn reconnect_resumes_from_committed_cursor_without_losing_events() -> TestResult {
    let full = consume(&mut ScriptedConnector::new(pages(), None), 4)?;
    let mut flaky = ScriptedConnector::new(pages(), Some(2));
    let with_reconnect = consume(&mut flaky, 4)?;
    assert_eq!(with_reconnect, full);
    assert_eq!(check_resume(&full, 1, &with_reconnect[2..]), []);
    Ok(())
}

#[test]
fn detects_unstable_event_ids() {
    let batches = vec![
        InboundBatch {
            events: vec![comment("m1", "u1", "lighter")],
            cursor: ResumeCursor::new("1").ok(),
        },
        InboundBatch {
            events: vec![comment("m1", "u1", "edited")],
            cursor: ResumeCursor::new("2").ok(),
        },
    ];
    assert_eq!(
        check_stream(Platform::Simulator, COMMENTS_WITH_RESUME, &batches),
        [ConformanceViolation::UnstableEventId {
            event_id: "m1".to_owned()
        }]
    );
}

#[test]
fn redelivering_the_same_event_is_allowed() {
    let batch = InboundBatch {
        events: vec![comment("m1", "u1", "lighter")],
        cursor: ResumeCursor::new("1").ok(),
    };
    assert_eq!(
        check_stream(
            Platform::Simulator,
            COMMENTS_WITH_RESUME,
            &[batch.clone(), batch]
        ),
        []
    );
}

#[test]
fn detects_missing_cursor_rejected_events_and_lost_events() {
    let batches = vec![InboundBatch {
        events: vec![InboundEvent {
            content: InboundContent::Join,
            ..comment("j1", "u1", "x")
        }],
        cursor: None,
    }];
    let violations = check_stream(Platform::Simulator, COMMENTS_WITH_RESUME, &batches);
    assert!(violations.contains(&ConformanceViolation::MissingCursor { batch_index: 0 }));
    assert!(
        violations
            .iter()
            .any(|violation| matches!(violation, ConformanceViolation::Rejected { .. }))
    );

    let full = vec![
        InboundBatch {
            events: vec![comment("m1", "u1", "a")],
            cursor: None,
        },
        InboundBatch {
            events: vec![comment("m2", "u2", "b")],
            cursor: None,
        },
    ];
    assert_eq!(
        check_resume(&full, 0, &[]),
        [ConformanceViolation::LostAfterResume {
            event_id: "m2".to_owned()
        }]
    );
    assert_eq!(
        check_resume(&full, 5, &[]),
        [ConformanceViolation::InvalidResumePoint { batch_index: 5 }]
    );
}

#[test]
fn detects_non_deterministic_mapping() {
    let samples = ["payload-1", "payload-2"];
    let mut calls = 0_u32;
    let violations = check_deterministic_mapping(&samples, |sample| {
        calls += 1;
        // Sinh ID theo bộ đếm: sai, vì cùng payload phải ra cùng event_id.
        Some(comment(&format!("{sample}-{calls}"), "u1", "x"))
    });
    assert_eq!(violations.len(), 2);
    assert_eq!(
        check_deterministic_mapping(&samples, |sample| Some(comment(sample, "u1", "x"))),
        []
    );
}
