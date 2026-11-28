use super::{
    ActivationUiError, DeviceRequestError, Onboarding, catalog_data_dir, studio_release,
    with_device_credentials,
};
use live_quiz_studio_runtime::{
    pack_selection::PersistenceError,
    package_cache::PackageCacheError,
    package_download::{
        DownloadError, PackageDownloadClient,
        install::{InstallError, InstallRequest},
    },
    package_verification::{RejectReason, TrustedSigningKeys},
};
use serde::Serialize;
use std::collections::HashSet;
use tauri::AppHandle;

#[derive(Serialize)]
pub(crate) struct CloudPackInstallReceipt {
    cleanup_pending: bool,
}

#[tauri::command]
pub(crate) async fn install_cloud_pack(
    app: AppHandle,
    onboarding: tauri::State<'_, Onboarding>,
    package_id: String,
) -> Result<CloudPackInstallReceipt, ActivationUiError> {
    let service = onboarding.service.as_ref().map_err(|error| *error)?;
    if !(1..=256).contains(&package_id.chars().count())
        || package_id.chars().any(char::is_control)
        || matches!(package_id.as_str(), "." | "..")
    {
        return Err(ActivationUiError::new("package_unavailable"));
    }
    let request = InstallRequest {
        data_dir: catalog_data_dir(&app)?,
        package_id,
        studio_version: studio_release()?,
        trusted_keys: trusted_keys(option_env!("LIVE_QUIZ_PACKAGE_TRUSTED_KEYS"))?,
    };
    let operation = onboarding.begin_device_operation()?;
    let client = PackageDownloadClient::new(&service.cloud.cloud_origin())
        .map_err(|_| ActivationUiError::new("package_download_failed"))?;
    let report = with_device_credentials(
        &service.vault,
        &operation,
        |current| async move { service.cloud.refresh(&current).await },
        |credentials| {
            let request = request.clone();
            let client = &client;
            async move {
                client
                    .install_catalog_package(credentials, request)
                    .await
                    .map_err(install_error)
            }
        },
    )
    .await?;
    Ok(CloudPackInstallReceipt {
        cleanup_pending: report.cleanup.is_err(),
    })
}

fn trusted_keys(setting: Option<&str>) -> Result<TrustedSigningKeys, ActivationUiError> {
    let setting = setting.ok_or(ActivationUiError::new("package_keys_unconfigured"))?;
    let invalid = ActivationUiError::new("package_keys_invalid");
    let mut keys = TrustedSigningKeys::default();
    let mut ids = HashSet::new();
    for entry in setting.split(',') {
        let (id, key) = entry.trim().split_once('=').ok_or(invalid)?;
        let valid_id = id.len() <= 64
            && id.split('-').all(|part| {
                !part.is_empty()
                    && part
                        .bytes()
                        .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
            });
        if !valid_id || !ids.insert(id) {
            return Err(invalid);
        }
        keys.insert_base64url(id, key).map_err(|_| invalid)?;
    }
    Ok(keys)
}

fn install_error(error: InstallError) -> DeviceRequestError {
    let code = match error {
        InstallError::Download(DownloadError::DeviceAccess(error)) => {
            return DeviceRequestError::Access(error);
        }
        InstallError::Download(DownloadError::HttpStatus(403)) => "package_access_denied",
        InstallError::Unavailable
        | InstallError::Download(DownloadError::HttpStatus(404 | 410))
        | InstallError::Cache(PackageCacheError::Persistence(
            PersistenceError::CachedPackageConflict | PersistenceError::GamePackUnavailable,
        )) => "package_unavailable",
        InstallError::Busy => "package_install_busy",
        InstallError::Download(DownloadError::Verification(RejectReason::StudioVersionTooOld)) => {
            "studio_update_required"
        }
        InstallError::Download(DownloadError::Verification(_) | DownloadError::WrongChecksum)
        | InstallError::Cache(PackageCacheError::Verification(_)) => "package_verification_failed",
        InstallError::Worker(_)
        | InstallError::Persistence(_)
        | InstallError::Cache(_)
        | InstallError::Download(DownloadError::Scratch { .. }) => "package_storage_error",
        _ => "package_download_failed",
    };
    DeviceRequestError::Operation(ActivationUiError::new(code))
}

#[cfg(test)]
mod tests {
    use super::*;
    use live_quiz_studio_runtime::device_activation::DeviceAccessError;

    #[test]
    fn accepts_only_unique_supported_build_keys() {
        const PUBLIC_KEY: &str = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";
        assert!(
            trusted_keys(Some(&format!(
                "release-1={PUBLIC_KEY}, release-2={PUBLIC_KEY}"
            )))
            .is_ok()
        );
        assert_eq!(
            trusted_keys(None).expect_err("missing keys").code,
            "package_keys_unconfigured"
        );
        for invalid in [
            String::new(),
            "release-1=short".to_owned(),
            format!("release-1={PUBLIC_KEY},release-1={PUBLIC_KEY}"),
            format!("release--1={PUBLIC_KEY}"),
        ] {
            assert_eq!(
                trusted_keys(Some(&invalid)).expect_err("invalid keys").code,
                "package_keys_invalid"
            );
        }
    }

    #[test]
    fn retries_only_typed_device_errors_and_leaves_entitlement_errors_visible() {
        assert!(matches!(
            install_error(InstallError::Download(DownloadError::DeviceAccess(
                DeviceAccessError::TokenExpired
            ))),
            DeviceRequestError::Access(DeviceAccessError::TokenExpired),
        ));
        assert!(matches!(
            install_error(InstallError::Download(DownloadError::HttpStatus(403))),
            DeviceRequestError::Operation(error) if error.code == "package_access_denied",
        ));
    }
}
