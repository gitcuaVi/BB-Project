//! Drives the real Cloud clients against a Cloud running on this machine (docs/operations/LOCAL_CLOUD.md).
//! Ignored by default: it needs the local stack, a published pack and a fresh activation code.
#![cfg(debug_assertions)]

use live_quiz_studio_runtime::{
    device_activation::DeviceActivationClient,
    package_download::{PackageDownloadClient, catalog::PackageChange, install::InstallRequest},
    package_verification::{StudioVersion, TrustedSigningKeys},
};
use std::env;

const STUDIO_VERSION: &str = "1.2.0";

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
    let version = StudioVersion::parse(STUDIO_VERSION).ok_or("invalid Studio version")?;
    let data = tempfile::tempdir()?;

    let activation = DeviceActivationClient::new(&origin)?;
    let first = activation
        .activate(&code, "Local Cloud check", STUDIO_VERSION)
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
