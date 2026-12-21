//! Events from an in-process platform connector (09.05). The connector hands over the platform's
//! own event; this module stamps it with the Engine's clock, normalizes it and sends it through
//! the same bounded ingress and durable dedup that the Simulator uses (ADR 0015, 0016, 0025).

use super::{EngineHandle, ingress::IngestOutcome, utc_text};
use live_quiz_connector_core::{
    ConnectorCapabilities, InboundEvent, NormalizationContext, ReceiveStamp, RejectionReason,
    UtcTimestamp, normalize_event,
};
use live_quiz_domain::{MonotonicMs, Platform};

/// What the Engine did with one event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NativeIngestOutcome {
    /// Buffered or applied by the Engine.
    Accepted,
    /// The Engine had already seen this `(platform, event_id)`.
    Duplicate,
    /// The event does not fit what the Engine can use right now. A stable code says why, for
    /// example `outside_answer_window`. Not an error of the connector.
    Rejected(&'static str),
    /// The event failed the platform-neutral checks before reaching the Engine.
    Invalid(&'static str),
    /// The Engine queue is full; send the same event again shortly.
    Backpressure,
    /// The Engine worker is gone or did not answer in time.
    Unavailable,
}

impl NativeIngestOutcome {
    /// The session this connector feeds is gone or cannot take events any more. Reading more
    /// chat would only be dropped, so the connector should stop.
    pub fn is_session_closed(self) -> bool {
        matches!(
            self,
            Self::Rejected("no_active_session" | "session_not_active" | "recovery_required")
        )
    }

    /// The open session is already bound to another platform or room, so this connector's events
    /// can never be used in it.
    pub fn is_source_conflict(self) -> bool {
        matches!(self, Self::Rejected("source_conflict" | "wrong_source"))
    }
}

/// Ingress for one platform. Cheap to clone.
#[derive(Debug, Clone)]
pub struct NativeEventIngress {
    engine: EngineHandle,
    context: NormalizationContext,
}

impl NativeEventIngress {
    pub fn new(
        engine: EngineHandle,
        platform: Platform,
        capabilities: ConnectorCapabilities,
    ) -> Self {
        Self {
            engine,
            context: NormalizationContext {
                platform,
                capabilities,
            },
        }
    }

    /// Normalizes and ingests one event. The Engine replaces the receive stamp with its own
    /// monotonic reading; the stamp here only has to be well formed.
    pub async fn submit(&self, inbound: InboundEvent) -> NativeIngestOutcome {
        let Some(stamp) = self.stamp() else {
            return NativeIngestOutcome::Unavailable;
        };
        let event = match normalize_event(self.context, inbound, stamp) {
            Ok(normalized) => normalized.event,
            Err(reason) => return NativeIngestOutcome::Invalid(reason_code(reason)),
        };
        let Ok(json) = serde_json::to_vec(&event) else {
            return NativeIngestOutcome::Invalid("unserializable_event");
        };
        match self
            .engine
            .ingest(json, Some(self.context.platform), None)
            .await
        {
            Ok(IngestOutcome::Accepted(_)) => NativeIngestOutcome::Accepted,
            Ok(IngestOutcome::Duplicate(_)) => NativeIngestOutcome::Duplicate,
            Ok(IngestOutcome::Rejected(code)) => NativeIngestOutcome::Rejected(code),
            Ok(IngestOutcome::Backpressure) => NativeIngestOutcome::Backpressure,
            Ok(IngestOutcome::Internal) | Err(_) => NativeIngestOutcome::Unavailable,
        }
    }

    fn stamp(&self) -> Option<ReceiveStamp> {
        let occurred_at =
            UtcTimestamp::parse(utc_text(self.engine.now_utc().unix_millis())).ok()?;
        let local_received_at = MonotonicMs::new(self.engine.clock.monotonic_ms()).ok()?;
        Some(ReceiveStamp {
            occurred_at,
            local_received_at,
        })
    }
}

fn reason_code(reason: RejectionReason) -> &'static str {
    reason.code()
}
