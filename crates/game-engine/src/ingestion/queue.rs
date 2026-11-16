use super::*;
use crate::{SessionEngine, SessionStore};
use live_quiz_connector_core::PlatformEventParts;

impl EventIngestion {
    /// JSON is the common PlatformEvent contract, never a raw platform payload.
    /// The worker retains the original receive stamp on retry; wire timestamps are not trusted.
    pub fn enqueue_json<S: SessionStore>(
        &mut self,
        engine: &SessionEngine<S>,
        json: &[u8],
        stamp: IngressStamp,
    ) -> EnqueueOutcome {
        let result = self.validate_enqueue(engine, json, stamp);
        match result {
            Ok(Some(queued)) => {
                self.queue.push_back(queued);
                self.metrics.queued_total = self.metrics.queued_total.saturating_add(1);
                self.metrics.high_watermark = self.metrics.high_watermark.max(self.queue.len());
                EnqueueOutcome::Queued
            }
            Ok(None) => {
                self.metrics.dropped_total = self.metrics.dropped_total.saturating_add(1);
                EnqueueOutcome::Backpressure
            }
            Err(reason) => {
                self.reject(reason);
                EnqueueOutcome::Rejected(reason)
            }
        }
    }
    fn validate_enqueue<S: SessionStore>(
        &mut self,
        engine: &SessionEngine<S>,
        json: &[u8],
        stamp: IngressStamp,
    ) -> Result<Option<QueuedEvent>, IngressRejection> {
        if stamp.clock.epoch != self.binding.epoch {
            return Err(IngressRejection::ClockEpochMismatch);
        }
        if self
            .last_received
            .is_some_and(|last| stamp.clock.now < last)
        {
            return Err(IngressRejection::ClockWentBack);
        }
        let session = engine
            .current
            .as_ref()
            .ok_or(IngressRejection::WrongSession)?;
        if session.session_id() != &self.binding.session_id || session.state().is_terminal() {
            return Err(IngressRejection::WrongSession);
        }
        if json.len() > MAX_EVENT_BYTES {
            return Err(IngressRejection::PayloadTooLarge);
        }
        // Check overflow before parsing or allocating an event. No unbounded retry buffer.
        if self.queue.len() == self.capacity {
            return Ok(None);
        }
        let event: PlatformEvent =
            serde_json::from_slice(json).map_err(|_| IngressRejection::InvalidEvent)?;
        if event.platform() != self.binding.platform || event.room_id() != &self.binding.room_id {
            return Err(IngressRejection::WrongSource);
        }
        let event = PlatformEvent::new(PlatformEventParts {
            event_id: event.event_id().clone(),
            platform: event.platform(),
            room_id: event.room_id().clone(),
            user: event.user().cloned(),
            content: event.content().clone(),
            platform_created_at: event.platform_created_at().cloned(),
            occurred_at: stamp.occurred_at,
            local_received_at: stamp.clock.now,
            // Extensions never affect game decisions and may contain sensitive adapter metadata.
            extensions: None,
        })
        .map_err(|_| IngressRejection::InvalidEvent)?;
        self.last_received = Some(stamp.clock.now);
        Ok(Some(QueuedEvent {
            event,
            round_id: engine
                .round
                .checkpoint
                .as_ref()
                .map(|r| r.round_id().clone()),
        }))
    }
}
