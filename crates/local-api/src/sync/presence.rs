use crate::{auth::LocalPrincipal, voice::OverlayClientId};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

/// Counts live WebSockets for one overlay identity without retaining socket or grant data.
#[derive(Debug, Clone)]
pub struct OverlayConnectionMonitor {
    client: OverlayClientId,
    connections: Arc<AtomicUsize>,
}

impl OverlayConnectionMonitor {
    pub fn new(client: OverlayClientId) -> Self {
        Self {
            client,
            connections: Arc::new(AtomicUsize::new(0)),
        }
    }

    pub fn client(&self) -> &OverlayClientId {
        &self.client
    }

    pub fn is_connected(&self) -> bool {
        self.connections.load(Ordering::Relaxed) > 0
    }

    pub(super) fn monitors(&self, principal: &LocalPrincipal) -> bool {
        matches!(principal, LocalPrincipal::Overlay(client) if client == &self.client)
    }

    pub(super) fn connected(&self) -> OverlayConnection<'_> {
        self.connections.fetch_add(1, Ordering::Relaxed);
        OverlayConnection(&self.connections)
    }
}

pub(super) struct OverlayConnection<'a>(&'a AtomicUsize);

impl Drop for OverlayConnection<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
}
