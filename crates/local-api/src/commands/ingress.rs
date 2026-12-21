//! PlatformEvent ingress trên Engine worker (06 prerequisite): một `EventIngestion` cho nguồn
//! hiện tại của session; event được drain ngay để kết quả trả về là kết quả xử lý thật.
use super::worker::Worker;
use super::{EngineStore, utc_text};
use live_quiz_connector_core::{PlatformEvent, RoomId, UtcTimestamp};
use live_quiz_domain::Platform;
use live_quiz_game_engine::ingestion::{
    EnqueueOutcome, EventIngestion, IngressBinding, IngressRejection, IngressStamp,
    MAX_EVENT_BYTES, RoutedEvent,
};
use std::num::NonZeroU16;

const INGRESS_QUEUE: usize = 1024;
const QUARANTINE: usize = 128;
const DRAIN_BUDGET: u16 = 256;

/// Một nguồn (platform, room) đang gắn với session hiện tại, với queue và quarantine riêng.
pub(crate) struct ActiveIngress {
    session_id: String,
    platform: Platform,
    room_id: RoomId,
    ingestion: EventIngestion,
}

/// Kết quả xử lý một event, đã qua dedup/window/scoring buffer của Engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum IngestOutcome {
    Accepted(&'static str),
    Duplicate(&'static str),
    Rejected(&'static str),
    /// Queue Engine đầy: caller giảm tốc rồi gửi lại cùng event_id.
    Backpressure,
    Internal,
}
impl IngestOutcome {
    pub(crate) fn status(self) -> &'static str {
        match self {
            Self::Accepted(_) => "accepted",
            Self::Duplicate(_) => "duplicate",
            Self::Rejected(_) => "rejected",
            Self::Backpressure => "backpressure",
            Self::Internal => "internal_error",
        }
    }
    pub(crate) fn code(self) -> Option<&'static str> {
        match self {
            Self::Accepted(code) | Self::Duplicate(code) | Self::Rejected(code) => Some(code),
            Self::Backpressure | Self::Internal => None,
        }
    }
}

impl<S: EngineStore> Worker<S> {
    pub(crate) fn ingest(
        &mut self,
        json: &[u8],
        required_platform: Option<Platform>,
    ) -> IngestOutcome {
        if json.len() > MAX_EVENT_BYTES {
            return IngestOutcome::Rejected(rejection_code(IngressRejection::PayloadTooLarge));
        }
        let Ok(event) = serde_json::from_slice::<PlatformEvent>(json) else {
            return IngestOutcome::Rejected(rejection_code(IngressRejection::InvalidEvent));
        };
        if required_platform.is_some_and(|platform| platform != event.platform()) {
            return IngestOutcome::Rejected(rejection_code(IngressRejection::WrongSource));
        }
        let Some(session) = self
            .engine
            .snapshot()
            .filter(|session| !session.state().is_terminal())
        else {
            return IngestOutcome::Rejected(rejection_code(IngressRejection::WrongSession));
        };
        let (Some(clock), Ok(occurred_at)) = (
            self.round_clock(),
            UtcTimestamp::parse(utc_text(self.now_utc().unix_millis())),
        ) else {
            return IngestOutcome::Internal;
        };
        let session_id = session.session_id().as_str().to_owned();
        // Sources belong to one session; a new session starts with none.
        if self
            .ingress
            .iter()
            .any(|source| source.session_id != session_id)
        {
            self.ingress.clear();
        }
        // One source per platform: a platform has one live room per session (ADR 0055). A second
        // room on the same platform conflicts; another platform is simply another source.
        match self
            .ingress
            .iter()
            .find(|source| source.platform == event.platform())
        {
            Some(source) if &source.room_id != event.room_id() => {
                return IngestOutcome::Rejected("source_conflict");
            }
            Some(_) => {}
            None => {
                let binding = IngressBinding {
                    session_id: session.session_id().clone(),
                    platform: event.platform(),
                    room_id: event.room_id().clone(),
                    epoch: self.epoch.clone(),
                };
                let Ok(ingestion) = EventIngestion::new(binding, INGRESS_QUEUE, QUARANTINE) else {
                    return IngestOutcome::Internal;
                };
                self.ingress.push(ActiveIngress {
                    session_id,
                    platform: event.platform(),
                    room_id: event.room_id().clone(),
                    ingestion,
                });
            }
        }
        let Some(active) = self
            .ingress
            .iter_mut()
            .find(|source| source.platform == event.platform())
        else {
            return IngestOutcome::Internal;
        };
        let stamp = IngressStamp {
            clock: clock.clone(),
            occurred_at,
        };
        match active.ingestion.enqueue_json(&self.engine, json, stamp) {
            EnqueueOutcome::Queued => {}
            EnqueueOutcome::Backpressure => return IngestOutcome::Backpressure,
            EnqueueOutcome::Rejected(reason) => {
                return IngestOutcome::Rejected(rejection_code(reason));
            }
        }
        // Queue luôn được drain hết sau mỗi ingest, nên event vừa enqueue là event cuối batch.
        let budget = NonZeroU16::new(DRAIN_BUDGET).unwrap_or(NonZeroU16::MIN);
        let mut last = None;
        let failure = loop {
            match active
                .ingestion
                .drain_and_poll(&mut self.engine, clock.clone(), budget)
            {
                Ok(batch) => {
                    last = batch.events.last().cloned().or(last);
                    if !batch.has_pending {
                        break None;
                    }
                }
                Err(error) => break Some(error.to_string()),
            }
        };
        if let Some(failure) = failure {
            self.record_error(&failure);
            return IngestOutcome::Internal;
        }
        match last {
            Some(routed) => routed_outcome(routed),
            None => IngestOutcome::Internal,
        }
    }
}

fn routed_outcome(routed: RoutedEvent) -> IngestOutcome {
    match routed {
        RoutedEvent::AnswerBuffered => IngestOutcome::Accepted("answer_buffered"),
        RoutedEvent::DuplicateAnswer => IngestOutcome::Duplicate("duplicate_answer"),
        RoutedEvent::DuplicateEvent => IngestOutcome::Duplicate("duplicate_event"),
        RoutedEvent::Gift { .. } => IngestOutcome::Accepted("gift"),
        RoutedEvent::Participant { .. } => IngestOutcome::Accepted("participant"),
        RoutedEvent::ConnectorStatus { .. } => IngestOutcome::Accepted("connector_status"),
        RoutedEvent::Rejected(reason) => IngestOutcome::Rejected(rejection_code(reason)),
    }
}

/// Mã ổn định cho simulator/diagnostics; không chứa payload hay identity.
pub(crate) fn rejection_code(reason: IngressRejection) -> &'static str {
    match reason {
        IngressRejection::InvalidCapacity => "invalid_capacity",
        IngressRejection::PayloadTooLarge => "payload_too_large",
        IngressRejection::InvalidEvent => "invalid_event",
        IngressRejection::WrongSource => "wrong_source",
        IngressRejection::WrongSession => "no_active_session",
        IngressRejection::ClockEpochMismatch => "clock_epoch_mismatch",
        IngressRejection::ClockWentBack => "clock_went_back",
        IngressRejection::NotActive => "session_not_active",
        IngressRejection::RecoveryRequired => "recovery_required",
        IngressRejection::StaleRound => "stale_round",
        IngressRejection::OutsideWindow => "outside_answer_window",
        IngressRejection::ParticipantLimit => "participant_limit",
        IngressRejection::AnswerBufferFull => "answer_buffer_full",
        IngressRejection::EventConflict => "event_conflict",
    }
}
