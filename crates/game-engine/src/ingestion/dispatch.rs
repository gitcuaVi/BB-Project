use super::*;
use crate::idempotency::{EventClaimOutcome, EventDedupStore, PlatformEventClaim};
use crate::{
    SessionEngine, SessionState, SessionStore,
    rounds::{AnswerAdmission, RoundError},
};
use live_quiz_connector_core::EventContent;
use live_quiz_domain::{AnswerEvent, AnswerText, Participant, ParticipantKey};

impl EventIngestion {
    /// Worker entry point: open countdown using receipt time, dispatch a bounded batch,
    /// and only close/score/timeout when the FIFO is empty. Never polls past a queued answer.
    /// Store errors propagate; an event not yet dispatched stays queued on countdown failure.
    pub fn drain_and_poll<S: crate::rounds::RoundStore + EventDedupStore>(
        &mut self,
        engine: &mut SessionEngine<S>,
        clock: RoundClock,
        budget: std::num::NonZeroU16,
    ) -> Result<IngestionBatch, crate::EngineError<S::Error>> {
        // A foreign session/epoch must never advance the Engine through this ingress.
        if clock.epoch != self.binding.epoch {
            return Err(RoundError::ClockEpochMismatch.into());
        }
        if self.last_received.is_some_and(|last| clock.now < last) {
            return Err(RoundError::ClockWentBack.into());
        }
        if engine
            .current
            .as_ref()
            .is_none_or(|s| s.session_id() != &self.binding.session_id)
        {
            return Err(crate::SessionError::SessionMismatch.into());
        }
        let mut batch = IngestionBatch {
            events: Vec::new(),
            round_transitions: Vec::new(),
            has_pending: false,
        };
        for _ in 0..budget.get() {
            let Some(front) = self.queue.front() else {
                break;
            };
            if front.event.local_received_at() > clock.now {
                return Err(RoundError::ClockWentBack.into());
            }
            if engine.round.checkpoint.as_ref().is_some_and(|r| {
                r.state() == live_quiz_domain::RoundState::Countdown
                    && front.round_id.as_ref() == Some(r.round_id())
                    && r.accept_from()
                        .is_some_and(|from| front.event.local_received_at() >= from)
            }) {
                if let Some(transition) = engine.poll_round(RoundClock {
                    epoch: self.binding.epoch.clone(),
                    now: front.event.local_received_at(),
                })? {
                    batch.round_transitions.push(transition);
                }
            }
            if let Some(routed) = self.process_next(engine)? {
                batch.events.push(routed);
            }
        }
        batch.has_pending = !self.queue.is_empty();
        if !batch.has_pending {
            if let Some(transition) = engine.poll_round(clock)? {
                batch.round_transitions.push(transition);
            }
        }
        Ok(batch)
    }
    /// Drain a bounded batch before calling poll_round with the current clock.
    /// Otherwise already closed rounds reject delayed comments instead of reopening/scoring twice.
    pub fn process_next<S: EventDedupStore>(
        &mut self,
        engine: &mut SessionEngine<S>,
    ) -> Result<Option<RoutedEvent>, crate::EngineError<S::Error>> {
        let Some(front) = self.queue.front() else {
            return Ok(None);
        };
        // Claim before applying any participation/answer/status effect. On store error retain
        // the event and original receive stamp; no state or metrics change before retry.
        let claim_outcome = if let Some(session) = engine
            .current
            .as_ref()
            .filter(|s| s.session_id() == &self.binding.session_id && !s.state().is_terminal())
        {
            Some(
                engine
                    .store
                    .claim_platform_event(&PlatformEventClaim {
                        session_id: session.session_id().clone(),
                        session_revision: session.revision(),
                        round_sequence: session.round_sequence(),
                        platform: front.event.platform(),
                        event_id: front.event.event_id().clone(),
                        event_type: front.event.event_type(),
                        epoch: self.binding.epoch.clone(),
                        received_at: front.event.local_received_at(),
                    })
                    .map_err(crate::EngineError::Store)?,
            )
        } else {
            None
        };
        let Some(queued) = self.queue.pop_front() else {
            return Ok(None);
        };
        if claim_outcome == Some(EventClaimOutcome::Duplicate) {
            self.metrics.duplicate_total = self.metrics.duplicate_total.saturating_add(1);
            return Ok(Some(RoutedEvent::DuplicateEvent));
        }
        let routed = self.dispatch(engine, queued);
        match &routed {
            RoutedEvent::Rejected(reason) => self.reject(*reason),
            RoutedEvent::DuplicateAnswer => {
                self.metrics.duplicate_total = self.metrics.duplicate_total.saturating_add(1)
            }
            _ => self.metrics.accepted_total = self.metrics.accepted_total.saturating_add(1),
        }
        Ok(Some(routed))
    }
    fn dispatch<S: SessionStore>(
        &self,
        engine: &mut SessionEngine<S>,
        queued: QueuedEvent,
    ) -> RoutedEvent {
        match self.route(engine, queued) {
            Ok(routed) => routed,
            Err(reason) => RoutedEvent::Rejected(reason),
        }
    }
    fn route<S: SessionStore>(
        &self,
        engine: &mut SessionEngine<S>,
        queued: QueuedEvent,
    ) -> Result<RoutedEvent, IngressRejection> {
        let session = engine
            .current
            .as_ref()
            .ok_or(IngressRejection::WrongSession)?;
        if session.session_id() != &self.binding.session_id || session.state().is_terminal() {
            return Err(IngressRejection::WrongSession);
        }
        let event = queued.event;
        if let EventContent::ConnectorStatus { status, .. } = event.content() {
            // Health is informational; connector events cannot transition a game session.
            return Ok(RoutedEvent::ConnectorStatus { health: *status });
        }
        if session.state() != SessionState::Active {
            return Err(IngressRejection::NotActive);
        }
        if engine.needs_round_recovery() {
            return Err(IngressRejection::RecoveryRequired);
        }
        let user = event.user().ok_or(IngressRejection::InvalidEvent)?;
        let participant = Participant::new(
            ParticipantKey {
                platform: event.platform(),
                user_id: user.platform_user_id.clone(),
            },
            user.display_name.clone(),
            user.avatar_url.clone(),
        );
        match event.content() {
            EventContent::Comment { text } => {
                let round = engine
                    .round
                    .checkpoint
                    .as_ref()
                    .ok_or(IngressRejection::StaleRound)?;
                if queued.round_id.as_ref() != Some(round.round_id()) {
                    return Err(IngressRejection::StaleRound);
                }
                let answer = AnswerEvent::new(
                    event.event_id().clone(),
                    round.round_id().clone(),
                    participant,
                    AnswerText::new(text.clone()).map_err(|_| IngressRejection::InvalidEvent)?,
                    event.local_received_at(),
                );
                match engine
                    .admit_answer(answer, &self.binding.epoch)
                    .map_err(map_round)?
                {
                    AnswerAdmission::Buffered => Ok(RoutedEvent::AnswerBuffered),
                    AnswerAdmission::AlreadyBuffered => Ok(RoutedEvent::DuplicateAnswer),
                }
            }
            content => {
                engine
                    .record_participant(&participant)
                    .map_err(|error| match error {
                        crate::SessionError::ParticipantLimit => IngressRejection::ParticipantLimit,
                        _ => IngressRejection::NotActive,
                    })?;
                Ok(match content {
                    EventContent::Gift { gift_count, .. } => {
                        RoutedEvent::Gift { count: *gift_count }
                    }
                    _ => RoutedEvent::Participant {
                        event_type: event.event_type(),
                    },
                })
            }
        }
    }
}
fn map_round(error: RoundError) -> IngressRejection {
    match error {
        RoundError::RecoveryRequired => IngressRejection::RecoveryRequired,
        RoundError::ClockEpochMismatch => IngressRejection::ClockEpochMismatch,
        RoundError::BufferFull => IngressRejection::AnswerBufferFull,
        RoundError::EventConflict => IngressRejection::EventConflict,
        RoundError::OutsideWindow | RoundError::InvalidState => IngressRejection::OutsideWindow,
        RoundError::NotActive => IngressRejection::NotActive,
        _ => IngressRejection::StaleRound,
    }
}
