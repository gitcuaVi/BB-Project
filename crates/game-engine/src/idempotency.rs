//! Durable identities only; raw event text and secrets never enter this port.
use crate::{
    CommandId, EngineError, SessionEngine, SessionEvent, SessionStore,
    rounds::{RoundEvent, RoundStore},
};
use live_quiz_connector_core::EventType;
use live_quiz_domain::{
    EventId, MonotonicMs, Platform, SessionId, ids::ClockEpochId, recovery::EventSequence,
};

#[derive(Debug, Clone)]
pub struct PlatformEventClaim {
    pub session_id: SessionId,
    pub session_revision: EventSequence,
    pub round_sequence: EventSequence,
    pub platform: Platform,
    pub event_id: EventId,
    pub event_type: EventType,
    pub epoch: ClockEpochId,
    pub received_at: MonotonicMs,
}
impl PlatformEventClaim {
    pub fn event_type_name(&self) -> &'static str {
        match self.event_type {
            EventType::Comment => "comment",
            EventType::Gift => "gift",
            EventType::LikeBatch => "like_batch",
            EventType::Follow => "follow",
            EventType::Share => "share",
            EventType::Join => "join",
            EventType::Subscription => "subscription",
            EventType::ConnectorStatus => "connector_status",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventClaimOutcome {
    Claimed,
    Duplicate,
}
pub trait EventDedupStore: SessionStore {
    /// Atomic first-writer claim under a session/round cursor guard. Duplicate is a no-op,
    /// regardless of reconnect receipt time or payload. Retain until owner session deletion.
    fn claim_platform_event(
        &mut self,
        claim: &PlatformEventClaim,
    ) -> Result<EventClaimOutcome, Self::Error>;
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommandReceipt {
    Session(Box<SessionEvent>),
    Round(Box<RoundEvent>),
}
impl<S: RoundStore> SessionEngine<S> {
    /// A virtual registry over the durable lifecycle/round receipts; never an unbounded RAM cache.
    /// Internal receipt contains checkpoints and must not be sent directly to a frontend.
    pub fn registered_command(
        &mut self,
        id: &CommandId,
    ) -> Result<Option<CommandReceipt>, EngineError<S::Error>> {
        if let Some(receipt) = self
            .store
            .find_session_command(id)
            .map_err(EngineError::Store)?
        {
            return Ok(Some(CommandReceipt::Session(Box::new(receipt))));
        }
        Ok(self
            .store
            .find_round_command(id)
            .map_err(EngineError::Store)?
            .map(|receipt| CommandReceipt::Round(Box::new(receipt))))
    }
}
