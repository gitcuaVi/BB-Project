use live_quiz_local_api::*;
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};
type TestResult = Result<(), Box<dyn std::error::Error>>;

#[tokio::test]
async fn lock_owner_child() -> TestResult {
    let Some(root) = std::env::var_os("LQS_HTTP_LOCK_CHILD") else {
        return Ok(());
    };
    let root = PathBuf::from(root);
    let server = BoundServer::bind(BootstrapConfig {
        lock_path: root.join("server.lock"),
        preferred_port: None,
        overlay: OverlayAssets::load(&root.join("overlay"))?,
        voice: None,
        commands: None,
    })
    .await?;
    std::fs::write(
        root.join("child.ready"),
        server.address().port().to_string(),
    )?;
    // Keep the lease live until the parent kills this isolated test process.
    let _owner = server;
    std::future::pending::<()>().await;
    Ok(())
}

#[tokio::test]
async fn killed_process_releases_os_lease_and_stale_metadata_can_be_replaced() -> TestResult {
    let directory = tempfile::tempdir()?;
    let root = directory.path();
    std::fs::create_dir(root.join("overlay"))?;
    std::fs::write(
        root.join("overlay/index.html"),
        format!("<meta content=\"{OVERLAY_CSP}\">"),
    )?;
    let mut child = std::process::Command::new(std::env::current_exe()?)
        .args(["--exact", "lock_owner_child", "--nocapture"])
        .env("LQS_HTTP_LOCK_CHILD", root)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()?;
    let deadline = Instant::now() + Duration::from_secs(5);
    while !root.join("child.ready").exists() && Instant::now() < deadline {
        if child.try_wait()?.is_some() {
            return Err("child exited before locking".into());
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    if !root.join("child.ready").exists() {
        child.kill()?;
        child.wait()?;
        return Err("child lock timeout".into());
    }
    let overlay = OverlayAssets::load(&root.join("overlay"))?;
    let second = BoundServer::bind(BootstrapConfig {
        lock_path: root.join("server.lock"),
        preferred_port: None,
        overlay: overlay.clone(),
        voice: None,
        commands: None,
    })
    .await;
    child.kill()?;
    child.wait()?;
    assert!(matches!(second, Err(BootstrapError::AlreadyRunning)));
    assert!(!std::fs::read(root.join("server.lock"))?.is_empty());
    let server = BoundServer::bind(BootstrapConfig {
        lock_path: root.join("server.lock"),
        preferred_port: None,
        overlay,
        voice: None,
        commands: None,
    })
    .await?;
    let metadata: serde_json::Value =
        serde_json::from_slice(&std::fs::read(root.join("server.lock"))?)?;
    assert_eq!(metadata["port"], server.address().port());
    Ok(())
}
