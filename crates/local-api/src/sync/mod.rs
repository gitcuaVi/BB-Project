//! 05.04 — WebSocket state sync: snapshot handshake, sequence-numbered delta, resync,
//! heartbeat và bounded outbound queue. Engine worker publish; handler chỉ đọc stream.
mod stream;
#[cfg(test)]
mod tests;
mod view;
mod ws;

pub use stream::StateStream;
pub(crate) use view::build_view;
pub(crate) use ws::routes;

use crate::auth::LocalAuth;

/// Cấu hình route `/ws/overlay` và `/ws/control`: cần auth và stream do Engine worker publish.
#[derive(Debug, Clone)]
pub struct StateSyncApi {
    auth: LocalAuth,
    stream: StateStream,
    pub(crate) shutdown: Option<tokio::sync::watch::Receiver<()>>,
}
impl StateSyncApi {
    pub fn new(auth: LocalAuth, stream: StateStream) -> Self {
        Self {
            auth,
            stream,
            shutdown: None,
        }
    }
}
