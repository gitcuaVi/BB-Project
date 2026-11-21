//! Loopback bootstrap, overlay assets, avatar proxy và voice playback routes.
//! Engine commands/auth/WebSocket sync follow in 05.02–05.04.
mod assets;
pub mod auth;
pub mod avatar;
pub mod commands;
mod error;
mod instance;
mod json;
mod routes;
pub mod voice;
pub use assets::{OVERLAY_CSP, OverlayAssets};
pub use error::BootstrapError;
use instance::InstanceLease;
use std::{
    future::Future,
    net::{Ipv4Addr, SocketAddr},
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};
use tokio::net::TcpListener;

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
    /// `None` (mặc định CLI) giữ mọi `/voice/*` ở 503 cho tới khi có auth 05.02 và producer 10.04.
    pub voice: Option<voice::VoicePlayback>,
    /// `None` (mặc định CLI) giữ `POST /control/commands` ở 503 cho tới khi app nối Engine worker.
    pub commands: Option<commands::CommandApi>,
}
pub struct BoundServer {
    listener: TcpListener,
    router: axum::Router,
    lease: InstanceLease,
    readiness: Readiness,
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
    pub async fn bind(config: BootstrapConfig) -> Result<Self, BootstrapError> {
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
        let readiness = Readiness::default();
        let router = routes::router(
            config.overlay,
            readiness.clone(),
            address.port(),
            routes::RouteServices {
                voice: config.voice,
                commands: config.commands,
            },
        );
        Ok(Self {
            listener,
            router,
            lease,
            readiness,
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
        let signal = async move {
            shutdown.await;
            readiness.set_ready(false);
        };
        let result = axum::serve(self.listener, self.router)
            .with_graceful_shutdown(signal)
            .await;
        self.readiness.set_ready(false);
        self.lease.clear()?;
        result.map_err(|e| BootstrapError::io("serve loopback API", e))
    }
}
