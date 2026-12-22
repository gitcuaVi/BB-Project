//! Hands the connector's events to the Engine and records what happened to them.

use super::Shared;
use live_quiz_connector_core::{
    ConnectorErrorCode, ConnectorHealth, InboundBatch, InboundEvent, ResumeCursor,
};
use live_quiz_connector_youtube::runner::{EventSink, SinkError};
use live_quiz_local_api::commands::{NativeEventIngress, NativeIngestOutcome};
use live_quiz_local_api::sync::StateStream;
use std::{sync::Arc, time::Duration};

/// The Engine queue holds 1,024 events; a full queue clears within a few polls.
const BACKPRESSURE_PAUSE: Duration = Duration::from_millis(100);
const BACKPRESSURE_ATTEMPTS: u32 = 50;

pub(super) struct EngineSink {
    ingress: NativeEventIngress,
    state: StateStream,
    shared: Arc<Shared>,
    /// The live chat the person picked. Events from any other room are not this game's.
    room: String,
}

impl EngineSink {
    pub(super) fn new(
        ingress: NativeEventIngress,
        state: StateStream,
        shared: Arc<Shared>,
        room: String,
    ) -> Self {
        Self {
            ingress,
            state,
            shared,
            room,
        }
    }

    fn give_up(&self, code: &'static str) -> SinkError {
        self.shared.set_sink_problem(code);
        SinkError::Closed
    }

    async fn deliver_one(&self, event: InboundEvent) -> Result<(), SinkError> {
        if event.room_id != self.room {
            self.shared.counters.rejected.add(1);
            return Ok(());
        }
        for _ in 0..BACKPRESSURE_ATTEMPTS {
            let outcome = self.ingress.submit(event.clone()).await;
            match outcome {
                NativeIngestOutcome::Accepted => self.shared.counters.accepted.add(1),
                NativeIngestOutcome::Duplicate => self.shared.counters.duplicates.add(1),
                NativeIngestOutcome::Invalid(_) => self.shared.counters.invalid.add(1),
                NativeIngestOutcome::Rejected(_) if outcome.is_session_closed() => {
                    return Err(self.give_up("session_closed"));
                }
                NativeIngestOutcome::Rejected(_) if outcome.is_source_conflict() => {
                    // The open session already belongs to another source, such as the Simulator
                    // or an earlier broadcast. Reading on would only throw every comment away.
                    return Err(self.give_up("session_source_conflict"));
                }
                NativeIngestOutcome::Rejected(_) => self.shared.counters.rejected.add(1),
                NativeIngestOutcome::Unavailable => {
                    return Err(self.give_up("engine_unavailable"));
                }
                NativeIngestOutcome::Backpressure => {
                    tokio::time::sleep(BACKPRESSURE_PAUSE).await;
                    continue;
                }
            }
            return Ok(());
        }
        // Still full after about five seconds: not lost, the page is read again once it clears.
        Err(SinkError::Busy)
    }
}

impl EventSink for EngineSink {
    async fn deliver(&mut self, batch: &InboundBatch) -> Result<(), SinkError> {
        for event in &batch.events {
            self.deliver_one(event.clone()).await?;
        }
        Ok(())
    }

    fn commit_cursor(&mut self, _cursor: &ResumeCursor) {
        // Studio does not persist the cursor yet. After a restart the first page repeats recent
        // messages and the Engine's durable dedup drops the ones it already took.
        self.shared.counters.pages.add(1);
    }

    fn health_changed(&mut self, health: ConnectorHealth, error: Option<ConnectorErrorCode>) {
        self.shared.set_health(health, error);
        self.state.set_connector(
            live_quiz_domain::Platform::Youtube,
            health,
            error.map(ConnectorErrorCode::as_str),
        );
    }
}
