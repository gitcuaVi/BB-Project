use crate::{auth::LocalPrincipal, voice::OverlayClientId};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OverlayConnectionGeneration(u64);

#[derive(Debug, Default)]
struct OverlayPresence {
    count: usize,
    generation: u64,
    /// Monotonic time the last live socket closed; cleared when a socket connects again.
    offline_since: Option<Instant>,
}

/// History of one overlay identity, for diagnostics such as a Browser Source that dropped or
/// reloaded during a live. Holds no socket or grant data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OverlayPresenceReport {
    pub is_connected: bool,
    /// Times the overlay went from no socket to at least one (first connection included). Each
    /// one after the first is a reload or a reconnect after a drop.
    pub connections_started: u64,
    /// How long the overlay has had no socket, while it is disconnected after having connected.
    pub offline_for: Option<Duration>,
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

    /// Current presence and its history since this runtime started.
    pub fn report(&self) -> OverlayPresenceReport {
        let presence = self.presence.lock().unwrap_or_else(PoisonError::into_inner);
        OverlayPresenceReport {
            is_connected: presence.count > 0,
            connections_started: presence.generation,
            offline_for: presence.offline_since.map(|since| since.elapsed()),
        }
    }

    pub(super) fn monitors(&self, principal: &LocalPrincipal) -> bool {
        matches!(principal, LocalPrincipal::Overlay(client) if client == &self.client)
    }

    pub(super) fn connected(&self) -> OverlayConnection<'_> {
        let mut presence = self.presence.lock().unwrap_or_else(PoisonError::into_inner);
        if presence.count == 0 {
            presence.generation = presence.generation.wrapping_add(1);
            presence.offline_since = None;
        }
        presence.count += 1;
        OverlayConnection(&self.presence)
    }
}

pub(super) struct OverlayConnection<'a>(&'a Mutex<OverlayPresence>);

impl Drop for OverlayConnection<'_> {
    fn drop(&mut self) {
        let mut presence = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        presence.count -= 1;
        if presence.count == 0 {
            presence.offline_since = Some(Instant::now());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::OverlayConnectionMonitor;
    use crate::voice::OverlayClientId;

    fn monitor() -> Result<OverlayConnectionMonitor, Box<dyn std::error::Error>> {
        Ok(OverlayConnectionMonitor::new(OverlayClientId::new(
            "obs-main",
        )?))
    }

    #[test]
    fn never_connected_is_not_reported_as_offline() -> Result<(), Box<dyn std::error::Error>> {
        let report = monitor()?.report();
        assert!(!report.is_connected);
        assert_eq!(report.connections_started, 0);
        assert_eq!(report.offline_for, None);
        Ok(())
    }

    #[test]
    fn a_drop_is_offline_until_a_socket_returns_and_a_return_counts_as_a_reload()
    -> Result<(), Box<dyn std::error::Error>> {
        let monitor = monitor()?;
        let first = monitor.connected();
        let report = monitor.report();
        assert!(report.is_connected);
        assert_eq!(report.connections_started, 1);
        assert_eq!(report.offline_for, None);

        drop(first);
        let dropped = monitor.report();
        assert!(!dropped.is_connected);
        assert!(dropped.offline_for.is_some());

        let _again = monitor.connected();
        let back = monitor.report();
        assert!(back.is_connected);
        assert_eq!(back.connections_started, 2);
        assert_eq!(back.offline_for, None);
        Ok(())
    }

    #[test]
    fn a_second_socket_on_the_same_overlay_is_not_a_reload()
    -> Result<(), Box<dyn std::error::Error>> {
        let monitor = monitor()?;
        let first = monitor.connected();
        let second = monitor.connected();
        drop(first);
        let report = monitor.report();
        assert!(report.is_connected);
        assert_eq!(report.connections_started, 1);
        assert_eq!(report.offline_for, None);
        drop(second);
        assert!(monitor.report().offline_for.is_some());
        Ok(())
    }
}
