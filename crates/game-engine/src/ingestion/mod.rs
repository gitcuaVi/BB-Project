//! Bounded single-owner ingress. Worker stamps before parsing, drains before deadline polling.
mod dispatch;
mod queue;

use crate::rounds::RoundClock;
use live_quiz_connector_core::{ConnectorHealth, EventType, PlatformEvent, RoomId, UtcTimestamp};
use live_quiz_domain::{Platform, RoundId, SessionId, ids::ClockEpochId};
use std::collections::VecDeque;

pub const MAX_EVENT_BYTES: usize = 16 * 1024;
pub const MAX_QUEUE_CAPACITY: usize = 4096;
pub const MAX_QUARANTINE_CAPACITY: usize = 128;

#[derive(Debug, Clone)]
pub struct IngressBinding {
    pub session_id: SessionId,
    pub platform: Platform,
    pub room_id: RoomId,
    pub epoch: ClockEpochId,
}
/// Trusted worker clock, captured before JSON decoding or waiting on the queue.
#[derive(Debug, Clone)]
pub struct IngressStamp {
    pub clock: RoundClock,
    pub occurred_at: UtcTimestamp,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IngressRejection {
    InvalidCapacity,
    PayloadTooLarge,
    InvalidEvent,
    WrongSource,
    WrongSession,
    ClockEpochMismatch,
    ClockWentBack,
    NotActive,
    RecoveryRequired,
    StaleRound,
    OutsideWindow,
    ParticipantLimit,
    AnswerBufferFull,
    EventConflict,
}
impl std::fmt::Display for IngressRejection {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "ingress rejected: {self:?}")
    }
}
impl std::error::Error for IngressRejection {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnqueueOutcome {
    Queued,
    /// Drop newest; caller must slow intake, drain, then retry with the original stamp.
    Backpressure,
    Rejected(IngressRejection),
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RoutedEvent {
    AnswerBuffered,
    DuplicateAnswer,
    DuplicateEvent,
    Gift { count: u32 },
    Participant { event_type: EventType },
    ConnectorStatus { health: ConnectorHealth },
    Rejected(IngressRejection),
}
#[derive(Debug)]
pub struct IngestionBatch {
    pub events: Vec<RoutedEvent>,
    pub round_transitions: Vec<crate::rounds::RoundOutcome>,
    pub has_pending: bool,
}
/// Counters saturate; no identity/payload labels. Accepted counts successful dispatches.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct IngestionMetrics {
    pub queued_total: u64,
    pub accepted_total: u64,
    pub rejected_total: u64,
    pub dropped_total: u64,
    pub duplicate_total: u64,
    pub quarantine_evicted_total: u64,
    pub high_watermark: usize,
}
// Never derive Debug: PlatformEvent contains raw chat and arbitrary connector extensions.
struct QueuedEvent {
    event: PlatformEvent,
    round_id: Option<RoundId>,
}
pub struct EventIngestion {
    binding: IngressBinding,
    capacity: usize,
    quarantine_capacity: usize,
    queue: VecDeque<QueuedEvent>,
    quarantine: VecDeque<IngressRejection>,
    last_received: Option<live_quiz_domain::MonotonicMs>,
    metrics: IngestionMetrics,
}
impl std::fmt::Debug for EventIngestion {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EventIngestion")
            .field("queued", &self.queue.len())
            .field("quarantined", &self.quarantine.len())
            .field("metrics", &self.metrics)
            .finish()
    }
}
impl EventIngestion {
    pub fn new(
        binding: IngressBinding,
        capacity: usize,
        quarantine_capacity: usize,
    ) -> Result<Self, IngressRejection> {
        if !(1..=MAX_QUEUE_CAPACITY).contains(&capacity)
            || !(1..=MAX_QUARANTINE_CAPACITY).contains(&quarantine_capacity)
        {
            return Err(IngressRejection::InvalidCapacity);
        }
        Ok(Self {
            binding,
            capacity,
            quarantine_capacity,
            queue: VecDeque::new(),
            quarantine: VecDeque::new(),
            last_received: None,
            metrics: IngestionMetrics::default(),
        })
    }
    pub fn metrics(&self) -> IngestionMetrics {
        self.metrics
    }
    pub fn queued_len(&self) -> usize {
        self.queue.len()
    }
    pub fn take_quarantined(&mut self) -> Option<IngressRejection> {
        self.quarantine.pop_front()
    }
    fn reject(&mut self, reason: IngressRejection) {
        self.metrics.rejected_total = self.metrics.rejected_total.saturating_add(1);
        if self.quarantine.len() == self.quarantine_capacity {
            self.quarantine.pop_front();
            self.metrics.quarantine_evicted_total =
                self.metrics.quarantine_evicted_total.saturating_add(1);
        }
        self.quarantine.push_back(reason);
    }
}
