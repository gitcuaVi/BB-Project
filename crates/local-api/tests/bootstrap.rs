use live_quiz_local_api::*;
use std::{net::SocketAddr, path::Path, time::Duration};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
    sync::oneshot,
};
type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

fn assets(root: &Path) -> TestResult<OverlayAssets> {
    std::fs::create_dir_all(root.join("assets"))?;
    std::fs::write(
        root.join("index.html"),
        format!(
            "<meta http-equiv=\"Content-Security-Policy\" content=\"{OVERLAY_CSP}\"><script src=\"./assets/app.js\"></script>"
        ),
    )?;
    std::fs::write(root.join("assets/app.js"), "window.overlay=true;")?;
    std::fs::write(root.join("assets/app.js.map"), "private-source-map")?;
    Ok(OverlayAssets::load(root)?)
}
async fn request(address: SocketAddr, path: &str, headers: &str) -> TestResult<String> {
    let mut stream = TcpStream::connect(address).await?;
    stream
        .write_all(
            format!("GET {path} HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n{headers}\r\n")
                .as_bytes(),
        )
        .await?;
    let mut response = Vec::new();
    tokio::time::timeout(
        Duration::from_secs(3),
        stream.take(100_000).read_to_end(&mut response),
    )
    .await??;
    Ok(String::from_utf8(response)?)
}
async fn start(
    root: &Path,
) -> TestResult<(
    SocketAddr,
    Readiness,
    oneshot::Sender<()>,
    tokio::task::JoinHandle<Result<(), BootstrapError>>,
)> {
    let overlay = assets(&root.join("overlay"))?;
    let server = BoundServer::bind(BootstrapConfig {
        lock_path: root.join("server.lock"),
        preferred_port: None,
        overlay,
        voice: None,
        commands: None,
    })
    .await?;
    let address = server.address();
    let readiness = server.readiness();
    let (sender, receiver) = oneshot::channel();
    let serving = tokio::spawn(server.serve(async {
        let _ = receiver.await;
    }));
    Ok((address, readiness, sender, serving))
}
#[tokio::test]
async fn health_and_readiness_are_separate_and_shutdown_releases_lock() -> TestResult {
    let directory = tempfile::tempdir()?;
    let (address, readiness, sender, serving) = start(directory.path()).await?;
    assert_eq!(address.ip(), std::net::Ipv4Addr::LOCALHOST);
    assert!(
        request(address, "/health", "")
            .await?
            .starts_with("HTTP/1.1 200")
    );
    assert!(
        request(address, "/ready", "")
            .await?
            .starts_with("HTTP/1.1 503")
    );
    readiness.set_ready(true);
    assert!(
        request(address, "/ready", "")
            .await?
            .contains("\"ready\":true")
    );
    sender.send(()).map_err(|_| "send shutdown")?;
    tokio::time::timeout(Duration::from_secs(3), serving).await???;
    assert!(!readiness.is_ready());
    assert!(std::fs::read(directory.path().join("server.lock"))?.is_empty());
    let next = BoundServer::bind(BootstrapConfig {
        lock_path: directory.path().join("server.lock"),
        preferred_port: None,
        overlay: OverlayAssets::load(&directory.path().join("overlay"))?,
        voice: None,
        commands: None,
    })
    .await?;
    drop(next);
    Ok(())
}
#[tokio::test]
async fn overlay_has_csp_mime_and_no_source_map_or_traversal() -> TestResult {
    let directory = tempfile::tempdir()?;
    let (address, _, sender, serving) = start(directory.path()).await?;
    let html = request(address, "/overlay/", "").await?;
    assert!(html.starts_with("HTTP/1.1 200"));
    assert!(html.contains(&format!("content-security-policy: {OVERLAY_CSP}")));
    assert!(html.contains("x-content-type-options: nosniff"));
    let script = request(address, "/overlay/assets/app.js", "").await?;
    assert!(script.contains("text/javascript"));
    assert!(script.contains("window.overlay=true"));
    for path in [
        "/overlay/assets/app.js.map",
        "/overlay/%2e%2e/Cargo.toml",
        "/overlay/%2eenv",
        "/overlay/missing.js",
        "/overlay/assets%5capp.js",
    ] {
        assert!(
            request(address, path, "")
                .await?
                .starts_with("HTTP/1.1 404"),
            "{path}"
        );
    }
    assert!(
        request(address, "/overlay", "")
            .await?
            .starts_with("HTTP/1.1 308")
    );
    sender.send(()).map_err(|_| "shutdown")?;
    serving.await??;
    Ok(())
}
#[tokio::test]
async fn external_origins_and_rebinding_hosts_are_rejected() -> TestResult {
    let directory = tempfile::tempdir()?;
    let (address, _, sender, serving) = start(directory.path()).await?;
    for origin in ["https://evil.example", "null", "http://127.0.0.1:1"] {
        assert!(
            request(address, "/health", &format!("Origin: {origin}\r\n"))
                .await?
                .starts_with("HTTP/1.1 403")
        );
    }
    assert!(
        request(address, "/health", &format!("Origin: http://{address}\r\n"))
            .await?
            .starts_with("HTTP/1.1 200")
    );
    let mut stream = TcpStream::connect(address).await?;
    stream
        .write_all(b"GET /health HTTP/1.1\r\nHost: evil.example\r\nConnection: close\r\n\r\n")
        .await?;
    let mut response = String::new();
    stream.read_to_string(&mut response).await?;
    assert!(response.starts_with("HTTP/1.1 403"));
    sender.send(()).map_err(|_| "shutdown")?;
    serving.await??;
    Ok(())
}
#[tokio::test]
async fn occupied_preferred_port_falls_back_and_second_owner_cannot_overwrite_metadata()
-> TestResult {
    let directory = tempfile::tempdir()?;
    let overlay = assets(&directory.path().join("overlay"))?;
    let occupied = tokio::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0)).await?;
    let port = occupied.local_addr()?.port();
    let lock = directory.path().join("server.lock");
    let server = BoundServer::bind(BootstrapConfig {
        lock_path: lock.clone(),
        preferred_port: Some(port),
        overlay: overlay.clone(),
        voice: None,
        commands: None,
    })
    .await?;
    assert_ne!(server.address().port(), port);
    let before = std::fs::read(&lock)?;
    assert!(matches!(
        BoundServer::bind(BootstrapConfig {
            lock_path: lock.clone(),
            preferred_port: None,
            overlay: overlay.clone(),
            voice: None,
            commands: None,
        })
        .await,
        Err(BootstrapError::AlreadyRunning)
    ));
    assert_eq!(std::fs::read(&lock)?, before);
    drop(server);
    // Stale metadata after an abrupt owner drop does not block the OS lock.
    assert!(
        BoundServer::bind(BootstrapConfig {
            lock_path: lock,
            preferred_port: None,
            overlay,
            voice: None,
            commands: None,
        })
        .await
        .is_ok()
    );
    Ok(())
}
#[tokio::test]
async fn audio_stays_unavailable_and_avatar_rejects_unsafe_input() -> TestResult {
    let directory = tempfile::tempdir()?;
    let (address, _, sender, serving) = start(directory.path()).await?;
    for path in ["/voice/job-1", "/voice/dm9pY2UtMQ/manifest"] {
        assert!(
            request(address, path, "")
                .await?
                .starts_with("HTTP/1.1 503")
        );
    }
    assert!(
        request(address, "/avatar?src=http://example.com/a.png", "")
            .await?
            .starts_with("HTTP/1.1 400")
    );
    assert!(
        request(address, "/avatar?src=https://127.0.0.1/a.png", "")
            .await?
            .starts_with("HTTP/1.1 403")
    );
    assert!(
        request(
            address,
            "/avatar?src=https://example.com/a.png",
            "Sec-Fetch-Site: cross-site\r\n"
        )
        .await?
        .starts_with("HTTP/1.1 403")
    );
    sender.send(()).map_err(|_| "shutdown")?;
    serving.await??;
    Ok(())
}
#[test]
fn assets_require_current_csp_and_apply_file_size_limit() -> TestResult {
    let directory = tempfile::tempdir()?;
    std::fs::write(
        directory.path().join("index.html"),
        "<html>missing policy</html>",
    )?;
    assert!(matches!(
        OverlayAssets::load(directory.path()),
        Err(BootstrapError::InvalidAssets)
    ));
    let source = include_str!("../../../apps/overlay/index.html");
    assert!(source.contains(OVERLAY_CSP));
    assets(directory.path())?;
    let file = std::fs::File::create(directory.path().join("assets/large.js"))?;
    file.set_len(8 * 1024 * 1024 + 1)?;
    assert!(matches!(
        OverlayAssets::load(directory.path()),
        Err(BootstrapError::AssetLimit)
    ));
    Ok(())
}
