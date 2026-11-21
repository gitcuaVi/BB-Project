use live_quiz_local_api::{BootstrapConfig, BoundServer, OverlayAssets};
use std::path::PathBuf;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let arguments: Vec<_> = std::env::args_os().skip(1).collect();
    if !(2..=3).contains(&arguments.len()) {
        return Err(
            "usage: live-quiz-local-api <lock-file> <overlay-dist> [preferred-port]".into(),
        );
    }
    let preferred_port = arguments
        .get(2)
        .map(|port| {
            port.to_str()
                .ok_or("invalid port")?
                .parse::<u16>()
                .map_err(|_| "invalid port")
        })
        .transpose()?;
    let overlay = OverlayAssets::load(&PathBuf::from(&arguments[1]))?;
    let server = BoundServer::bind(BootstrapConfig {
        lock_path: PathBuf::from(&arguments[0]),
        preferred_port,
        overlay,
        // CLI bootstrap không có auth/Engine/voice: mọi route voice/command/WebSocket trả 503.
        services: Default::default(),
    })
    .await?;
    // Endpoint discovery is published to the lock file; no token or raw event logging.
    let (sender, receiver) = tokio::sync::oneshot::channel();
    let serving = tokio::spawn(server.serve(async {
        let _ = receiver.await;
    }));
    tokio::signal::ctrl_c().await?;
    // If the server already stopped the receiver may be gone; joining below reports its result.
    let _ = sender.send(());
    serving.await??;
    Ok(())
}
