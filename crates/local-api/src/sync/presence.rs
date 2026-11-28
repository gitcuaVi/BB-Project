use crate::{auth::LocalPrincipal, voice::OverlayClientId};
use std::sync::{Arc, Mutex, PoisonError};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OverlayConnectionGeneration(u64);

#[derive(Debug, Default)]
struct OverlayPresence {
    count: usize,
    generation: u64,
}

/// Counts live WebSockets for one overlay identity without retaining socket or grant data.
#[derive(Debug, Clone)]
pub struct OverlayConnectionMonitor {
    client: OverlayClientId,
    presence: Arc<Mutex<OverlayPresence>>,
}

impl OverlayConnectionMonitor {
    pub fn new(client: OverlayClientId) -> Self {
        Self {
            client,
            presence: Arc::new(Mutex::new(OverlayPresence::default())),
        }
    }

    pub fn client(&self) -> &OverlayClientId {
        &self.client
    }

    pub fn is_connected(&self) -> bool {
        self.active_generation().is_some()
    }

    /// Remains stable until the last live socket disconnects.
    pub fn active_generation(&self) -> Option<OverlayConnectionGeneration> {
        let presence = self.presence.lock().unwrap_or_else(PoisonError::into_inner);
        (presence.count > 0).then_some(OverlayConnectionGeneration(presence.generation))
    }

    pub(super) fn monitors(&self, principal: &LocalPrincipal) -> bool {
        matches!(principal, LocalPrincipal::Overlay(client) if client == &self.client)
    }

    pub(super) fn connected(&self) -> OverlayConnection<'_> {
        let mut presence = self.presence.lock().unwrap_or_else(PoisonError::into_inner);
        if presence.count == 0 {
            presence.generation = presence.generation.wrapping_add(1);
        }
        presence.count += 1;
        OverlayConnection(&self.presence)
    }
}

pub(super) struct OverlayConnection<'a>(&'a Mutex<OverlayPresence>);

impl Drop for OverlayConnection<'_> {
    fn drop(&mut self) {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).count -= 1;
    }
}
