//! Loopback Local API: overlay assets, avatar proxy, question images, voice playback, local auth, control commands
//! và WebSocket state sync (05.01–05.04).
mod assets;
pub mod auth;
pub mod avatar;
pub mod commands;
mod error;
mod instance;
mod json;
pub mod question_images;
mod routes;
pub mod sync;
pub mod voice;
pub use assets::{OVERLAY_CSP, OverlayAssets};
pub use error::BootstrapError;
use instance::InstanceLease;
pub use routes::RuntimeServices;
use std::{
    future::Future,
    net::{Ipv4Addr, SocketAddr},
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};
use tokio::{net::TcpListener, sync::watch};

#[derive(Debug, Clone, Default)]
pub struct Readiness(Arc<AtomicBool>);
impl Readiness {
    /// Application preflight owns this value. Binding HTTP alone does not make the game ready.
    pub fn set_ready(&self, ready: bool) {
        self.0.store(ready, Ordering::Release);
    }
    pub fn is_ready(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
}
#[derive(Debug)]
pub struct BootstrapConfig {
    pub lock_path: PathBuf,
    pub preferred_port: Option<u16>,
    pub overlay: OverlayAssets,
    /// Mặc định (CLI) không có service nào: voice/command/WebSocket routes đều trả 503.
    pub services: RuntimeServices,
}
pub struct BoundServer {
    listener: TcpListener,
    router: axum::Router,
    lease: InstanceLease,
    readiness: Readiness,
    websocket_shutdown: watch::Sender<()>,
    address: SocketAddr,
}
impl std::fmt::Debug for BoundServer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BoundServer")
            .field("address", &self.address)
            .finish_non_exhaustive()
    }
}
impl BoundServer {
    pub async fn bind(mut config: BootstrapConfig) -> Result<Self, BootstrapError> {
        let mut lease = InstanceLease::acquire(&config.lock_path)?;
        let requested = config.preferred_port.unwrap_or(0);
        let listener = match TcpListener::bind((Ipv4Addr::LOCALHOST, requested)).await {
            Ok(listener) => listener,
            Err(e) if requested != 0 && e.kind() == std::io::ErrorKind::AddrInUse => {
                TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
                    .await
                    .map_err(|e| BootstrapError::io("bind fallback loopback port", e))?
            }
            Err(e) => return Err(BootstrapError::io("bind loopback port", e)),
        };
        let address = listener
            .local_addr()
            .map_err(|e| BootstrapError::io("read loopback address", e))?;
        lease.publish(address.port())?;
        let readiness = config
            .services
            .commands
            .as_ref()
            .and_then(commands::CommandApi::start_readiness)
            .unwrap_or_default();
        let (websocket_shutdown, shutdown) = watch::channel(());
        if let Some(state) = &mut config.services.state {
            state.shutdown = Some(shutdown);
        }
        let router = routes::router(
            config.overlay,
            readiness.clone(),
            address.port(),
            config.services,
        );
        Ok(Self {
            listener,
            router,
            lease,
            readiness,
            websocket_shutdown,
            address,
        })
    }
    pub fn address(&self) -> SocketAddr {
        self.address
    }
    pub fn readiness(&self) -> Readiness {
        self.readiness.clone()
    }
    pub async fn serve<F: Future<Output = ()> + Send + 'static>(
        mut self,
        shutdown: F,
    ) -> Result<(), BootstrapError> {
        let readiness = self.readiness.clone();
        let websocket_shutdown = self.websocket_shutdown.clone();
        let signal = async move {
            shutdown.await;
            readiness.set_ready(false);
            websocket_shutdown.send_replace(());
        };
        let result = axum::serve(self.listener, self.router)
            .with_graceful_shutdown(signal)
            .await;
        self.readiness.set_ready(false);
        self.websocket_shutdown.send_replace(());
        self.lease.clear()?;
        result.map_err(|e| BootstrapError::io("serve loopback API", e))
    }
}
