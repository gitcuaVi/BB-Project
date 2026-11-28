use super::{ActivationService, ActivationUiError, DeviceOperation, Onboarding};
use crate::device_vault::{DeviceVault, VaultError};
use live_quiz_studio_runtime::{
    device_activation::{DeviceAccessError, DeviceCredentials, RefreshError},
    pack_selection::PersistenceError,
    package_download::{
        PackageDownloadClient,
        catalog::{
            CatalogError,
            browser::{CloudPackPage, cached_catalog_page},
        },
    },
    package_verification::StudioVersion,
};
use serde::Serialize;
use std::{
    future::Future,
    path::{Path, PathBuf},
    sync::Arc,
};
use tauri::{AppHandle, Manager};

pub(crate) mod download;

#[derive(Serialize)]
pub(crate) struct CatalogSyncProgress {
    has_more: bool,
    changed_count: usize,
}

#[tauri::command]
pub(crate) async fn cloud_catalog_page(
    app: AppHandle,
    onboarding: tauri::State<'_, Onboarding>,
    after: Option<String>,
) -> Result<CloudPackPage, ActivationUiError> {
    let service = onboarding.service.as_ref().map_err(|error| *error)?;
    let origin = service.cloud.cloud_origin();
    let database_path = catalog_data_dir(&app)?.join("local.sqlite");
    let version = studio_release()?;
    tauri::async_runtime::spawn_blocking(move || {
        cached_catalog_page(&database_path, &origin, version, after.as_deref())
            .map_err(catalog_error)
    })
    .await
    .map_err(|_| ActivationUiError::new("catalog_storage_error"))?
}

#[tauri::command]
pub(crate) async fn sync_cloud_catalog_page(
    app: AppHandle,
    onboarding: tauri::State<'_, Onboarding>,
) -> Result<CatalogSyncProgress, ActivationUiError> {
    let service = onboarding.service.as_ref().map_err(|error| *error)?;
    let operation = onboarding.begin_device_operation()?;
    let data_dir = catalog_data_dir(&app)?;
    service.sync_catalog(&data_dir, &operation).await
}

fn catalog_data_dir(app: &AppHandle) -> Result<PathBuf, ActivationUiError> {
    app.path()
        .app_local_data_dir()
        .map_err(|_| ActivationUiError::new("catalog_storage_error"))
}

fn studio_release() -> Result<StudioVersion, ActivationUiError> {
    StudioVersion::parse(env!("CARGO_PKG_VERSION"))
        .ok_or(ActivationUiError::new("studio_update_required"))
}

impl ActivationService {
    async fn sync_catalog(
        &self,
        data_dir: &Path,
        operation: &Arc<DeviceOperation>,
    ) -> Result<CatalogSyncProgress, ActivationUiError> {
        let client = PackageDownloadClient::new(&self.cloud.cloud_origin())
            .map_err(|_| ActivationUiError::new("catalog_unavailable"))?;
        let version = studio_release()?;
        let database_path = data_dir.join("local.sqlite");
        let database_path = database_path.as_path();
        let client = &client;
        let page = with_device_credentials(
            &self.vault,
            operation,
            |current| async move { self.cloud.refresh(&current).await },
            |credentials| async move {
                client
                    .sync_catalog_page(database_path, &credentials, version)
                    .await
                    .map_err(DeviceRequestError::from)
            },
        )
        .await?;
        Ok(CatalogSyncProgress {
            has_more: page.has_more,
            changed_count: page.changes.len(),
        })
    }
}

enum DeviceRequestError {
    Access(DeviceAccessError),
    Operation(ActivationUiError),
}

impl From<CatalogError> for DeviceRequestError {
    fn from(error: CatalogError) -> Self {
        match error {
            CatalogError::DeviceAccess(error) => Self::Access(error),
            error => Self::Operation(catalog_error(error)),
        }
    }
}

async fn with_device_credentials<T, Refresh, Request>(
    vault: &DeviceVault,
    operation: &Arc<DeviceOperation>,
    refresh: impl FnOnce(Arc<DeviceCredentials>) -> Refresh,
    mut request: impl FnMut(Arc<DeviceCredentials>) -> Request,
) -> Result<T, ActivationUiError>
where
    Refresh: Future<Output = Result<DeviceCredentials, RefreshError>>,
    Request: Future<Output = Result<T, DeviceRequestError>>,
{
    let credentials = vault_io(vault, operation, DeviceVault::load)
        .await?
        .ok_or(ActivationUiError::new("activation_required"))?;
    let credentials = Arc::new(credentials);
    let result = request(credentials.clone()).await;
    if !matches!(
        result,
        Err(DeviceRequestError::Access(DeviceAccessError::TokenExpired))
    ) {
        return device_request_result(vault, operation, result).await;
    }
    vault_io(vault, operation, DeviceVault::begin_refresh).await?;
    match refresh(credentials).await {
        Ok(issued) => {
            let saved = vault_io(vault, operation, move |vault| {
                vault.save_refresh(&issued)?;
                Ok(issued)
            })
            .await
            .map_err(|_| ActivationUiError::new("refresh_not_saved"))?;
            device_request_result(vault, operation, request(Arc::new(saved)).await).await
        }
        Err(RefreshError::RateLimited { retry_after }) => {
            vault_io(vault, operation, DeviceVault::restore_rate_limited_refresh).await?;
            Err(ActivationUiError {
                code: "rate_limited",
                retry_after_s: Some(retry_after.as_secs()),
            })
        }
        Err(RefreshError::Uncertain) => Err(ActivationUiError::new("refresh_uncertain")),
        Err(
            RefreshError::InvalidToken | RefreshError::TokenExpired | RefreshError::DeviceRevoked,
        ) => Err(ActivationUiError::new("activation_required")),
    }
}

async fn device_request_result<T>(
    vault: &DeviceVault,
    operation: &Arc<DeviceOperation>,
    result: Result<T, DeviceRequestError>,
) -> Result<T, ActivationUiError> {
    match result {
        Ok(page) => Ok(page),
        Err(DeviceRequestError::Access(
            DeviceAccessError::InvalidToken | DeviceAccessError::DeviceRevoked,
        )) => {
            // The next activation may replace this credential. A revoked device is never refreshed.
            vault_io(vault, operation, DeviceVault::begin_refresh).await?;
            Err(ActivationUiError::new("activation_required"))
        }
        Err(DeviceRequestError::Access(DeviceAccessError::TokenExpired)) => {
            Err(ActivationUiError::new("cloud_access_expired"))
        }
        Err(DeviceRequestError::Operation(error)) => Err(error),
    }
}

fn catalog_error(error: CatalogError) -> ActivationUiError {
    ActivationUiError::new(match error {
        CatalogError::Persistence(PersistenceError::CatalogOriginMismatch) => {
            "catalog_origin_changed"
        }
        CatalogError::Persistence(_) | CatalogError::Worker(_) => "catalog_storage_error",
        CatalogError::InvalidCursor => "catalog_page_invalid",
        _ => "catalog_unavailable",
    })
}

async fn vault_io<T: Send + 'static>(
    vault: &DeviceVault,
    operation: &Arc<DeviceOperation>,
    action: impl FnOnce(&DeviceVault) -> Result<T, VaultError> + Send + 'static,
) -> Result<T, VaultError> {
    let vault = vault.clone();
    let operation = operation.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _operation = operation;
        action(&vault)
    })
    .await
    .map_err(|_| VaultError::Unavailable)?
}

#[cfg(test)]
mod tests;
