//! Drives the real Cloud clients against a Cloud running on this machine (docs/operations/LOCAL_CLOUD.md).
//! Ignored by default: it needs the local stack, a published pack and a fresh activation code.

use live_quiz_studio_runtime::{
    device_activation::DeviceActivationClient,
    package_download::{PackageDownloadClient, catalog::PackageChange, install::InstallRequest},
    package_verification::{StudioVersion, TrustedSigningKeys},
};
use std::env;

/// The version the app really sends: a Cloud that rejects it is useless to this Studio.
fn studio_app_version() -> Option<&'static str> {
    include_str!("../../src-tauri/Cargo.toml")
        .lines()
        .find_map(|line| line.strip_prefix("version = \"")?.strip_suffix('"'))
}

#[tokio::test]
#[ignore = "needs infrastructure/local running; see docs/operations/LOCAL_CLOUD.md"]
async fn a_device_activates_refreshes_and_installs_the_published_pack()
-> Result<(), Box<dyn std::error::Error>> {
    let origin = env::var("LIVE_QUIZ_CLOUD_ORIGIN")?;
    let code = env::var("LIVE_QUIZ_LOCAL_ACTIVATION_CODE")?;
    let setting = env::var("LIVE_QUIZ_PACKAGE_TRUSTED_KEYS")?;
    let (key_id, key) = setting
        .split_once('=')
        .ok_or("expected key-id=public-key")?;
    let mut trusted_keys = TrustedSigningKeys::default();
    trusted_keys
        .insert_base64url(key_id, key)
        .map_err(|_| "invalid trusted key")?;
    let app_version = studio_app_version().ok_or("Studio version not found")?;
    let version = StudioVersion::parse(app_version).ok_or("invalid Studio version")?;
    let data = tempfile::tempdir()?;

    let activation = DeviceActivationClient::new(&origin)?;
    let first = activation
        .activate(&code, "Local Cloud check", app_version)
        .await?;
    let credentials = activation.refresh(&first).await?;

    let cloud = PackageDownloadClient::new(&origin)?;
    let mut newest = None;
    loop {
        let page = cloud
            .sync_catalog_page(&data.path().join("local.sqlite"), &credentials, version)
            .await?;
        for change in page.changes {
            if let PackageChange::Published(package) = change.package {
                newest = Some(package.package_id);
            }
        }
        if !page.has_more {
            break;
        }
    }
    let report = cloud
        .install_catalog_package(
            credentials,
            InstallRequest {
                data_dir: data.path().to_owned(),
                package_id: newest.ok_or("publish a pack first")?,
                studio_version: version,
                trusted_keys,
            },
        )
        .await?;
    report.cleanup?;
    Ok(())
}
