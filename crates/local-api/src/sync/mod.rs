//! 05.04 — WebSocket state sync: snapshot handshake, sequence-numbered delta, resync,
//! heartbeat và bounded outbound queue. Engine worker publish; handler chỉ đọc stream.
#[cfg(test)]
mod connection_tests;
mod presence;
mod stream;
#[cfg(test)]
mod tests;
mod view;
mod ws;

pub use presence::{OverlayConnectionGeneration, OverlayConnectionMonitor, OverlayPresenceReport};
pub use stream::{ConnectorStatus, StateStream};
pub(crate) use view::build_view;
pub(crate) use ws::routes;

use crate::auth::LocalAuth;

/// Cấu hình route `/ws/overlay` và `/ws/control`: cần auth và stream do Engine worker publish.
#[derive(Debug, Clone)]
pub struct StateSyncApi {
    auth: LocalAuth,
    stream: StateStream,
    overlay_monitor: Option<OverlayConnectionMonitor>,
    pub(crate) shutdown: Option<tokio::sync::watch::Receiver<()>>,
}
impl StateSyncApi {
    pub fn new(auth: LocalAuth, stream: StateStream) -> Self {
        Self {
            auth,
            stream,
            overlay_monitor: None,
            shutdown: None,
        }
    }

    /// Observe completed handshakes for one configured overlay client.
    pub fn with_overlay_monitor(mut self, monitor: OverlayConnectionMonitor) -> Self {
        self.overlay_monitor = Some(monitor);
        self
    }
}
