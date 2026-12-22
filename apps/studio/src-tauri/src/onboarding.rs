use crate::device_vault::{DeviceVault, VaultError};
use live_quiz_studio_runtime::device_activation::{
    ActivationError, DeviceActivationClient, DeviceCredentials,
};
use serde::Serialize;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

pub(crate) mod cloud_catalog;

const CLOUD_ORIGIN_VARIABLE: &str = "LIVE_QUIZ_CLOUD_ORIGIN";
/// Cloud address of this build, so an installed Studio opened from the Start menu needs no
/// environment. `LIVE_QUIZ_CLOUD_ORIGIN` at run time takes precedence.
const BUILT_IN_CLOUD_ORIGIN: Option<&str> = option_env!("LIVE_QUIZ_BUILT_IN_CLOUD_ORIGIN");

pub(crate) struct Onboarding {
    service: Result<ActivationService, ActivationUiError>,
    is_device_operation_in_progress: Arc<AtomicBool>,
}

struct ActivationService {
    cloud: DeviceActivationClient,
    vault: DeviceVault,
}

impl Onboarding {
    pub(crate) fn from_environment() -> Self {
        Self::from_origin_setting(origin_setting(
            std::env::var(CLOUD_ORIGIN_VARIABLE),
            BUILT_IN_CLOUD_ORIGIN,
        ))
    }

    fn from_origin_setting(setting: Result<String, std::env::VarError>) -> Self {
        let service = match setting {
            Ok(origin) => ActivationService::new(&origin),
            Err(std::env::VarError::NotPresent) => {
                Err(ActivationUiError::new("cloud_unconfigured"))
            }
            Err(std::env::VarError::NotUnicode(_)) => {
                Err(ActivationUiError::new("cloud_origin_invalid"))
            }
        };
        Self {
            service,
            is_device_operation_in_progress: Arc::new(AtomicBool::new(false)),
        }
    }

    fn begin_device_operation(&self) -> Result<Arc<DeviceOperation>, ActivationUiError> {
        self.is_device_operation_in_progress
            .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
            .map_err(|_| ActivationUiError::new("activation_in_progress"))?;
        Ok(Arc::new(DeviceOperation(
            self.is_device_operation_in_progress.clone(),
        )))
    }
}

fn origin_setting(
    from_environment: Result<String, std::env::VarError>,
    built_in: Option<&str>,
) -> Result<String, std::env::VarError> {
    match (from_environment, built_in) {
        (Err(std::env::VarError::NotPresent), Some(origin)) => Ok(origin.to_owned()),
        (setting, _) => setting,
    }
}

impl ActivationService {
    fn new(origin: &str) -> Result<Self, ActivationUiError> {
        let cloud = DeviceActivationClient::new(origin).map_err(ActivationUiError::from)?;
        let vault = DeviceVault::new(&cloud.cloud_origin()).map_err(ActivationUiError::from)?;
        Ok(Self { cloud, vault })
    }

    async fn state(&self) -> Result<ActivationState, ActivationUiError> {
        let vault = self.vault.clone();
        tauri::async_runtime::spawn_blocking(move || match vault.load() {
            Ok(Some(_)) => Ok(ActivationState::Activated),
            Ok(None) => Ok(ActivationState::AwaitingCode),
            Err(VaultError::ActivationRequired) => Ok(ActivationState::ReactivationRequired),
            Err(error) => Err(error.into()),
        })
        .await
        .map_err(|_| ActivationUiError::new("vault_failed"))?
    }
}

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ActivationState {
    Activated,
    AwaitingCode,
    ReactivationRequired,
}

#[derive(Debug, Clone, Copy, Serialize)]
pub(crate) struct ActivationUiError {
    code: &'static str,
    retry_after_s: Option<u64>,
}

impl ActivationUiError {
    fn new(code: &'static str) -> Self {
        Self {
            code,
            retry_after_s: None,
        }
    }
}

impl From<VaultError> for ActivationUiError {
    fn from(error: VaultError) -> Self {
        match error {
            VaultError::AlreadyActivated => Self::new("already_activated"),
            VaultError::ActivationRequired => Self::new("activation_required"),
            VaultError::InvalidRecord | VaultError::Unavailable => Self::new("vault_failed"),
        }
    }
}

impl From<ActivationError> for ActivationUiError {
    fn from(error: ActivationError) -> Self {
        Self::new(match error {
            ActivationError::InvalidCloudOrigin => "cloud_origin_invalid",
            ActivationError::InvalidCode => "code_invalid",
            ActivationError::InvalidDeviceName => "device_name_invalid",
            ActivationError::InvalidStudioVersion | ActivationError::UnsupportedStudio => {
                "studio_update_required"
            }
            ActivationError::CodeRejected => "code_rejected",
            ActivationError::TimedOut => "activation_uncertain",
            ActivationError::RateLimited { retry_after } => {
                return Self {
                    code: "rate_limited",
                    retry_after_s: Some(retry_after.as_secs()),
                };
            }
            ActivationError::Transport | ActivationError::CloudUnavailable { .. } => {
                "activation_uncertain"
            }
            ActivationError::UnexpectedStatus { .. } | ActivationError::InvalidResponse => {
                "cloud_response_invalid"
            }
        })
    }
}

struct DeviceOperation(Arc<AtomicBool>);

impl Drop for DeviceOperation {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

#[tauri::command]
pub(crate) async fn activation_state(
    onboarding: tauri::State<'_, Onboarding>,
) -> Result<ActivationState, ActivationUiError> {
    let _operation = onboarding.begin_device_operation()?;
    onboarding
        .service
        .as_ref()
        .map_err(|error| *error)?
        .state()
        .await
}

#[tauri::command]
pub(crate) async fn activate_device(
    onboarding: tauri::State<'_, Onboarding>,
    activation_code: String,
    device_name: String,
) -> Result<(), ActivationUiError> {
    let service = onboarding.service.as_ref().map_err(|error| *error)?;
    let operation = onboarding.begin_device_operation()?;
    if matches!(service.state().await?, ActivationState::Activated) {
        return Err(ActivationUiError::new("already_activated"));
    }
    let credentials = service
        .cloud
        .activate(&activation_code, &device_name, env!("CARGO_PKG_VERSION"))
        .await?;
    let vault = service.vault.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _operation = operation;
        save_issued_credentials(&vault, &credentials)
    })
    .await
    .map_err(|_| ActivationUiError::new(ISSUED_NOT_SAVED))?
}

/// Cloud has already consumed the code and registered the device, so any failure here
/// means the user must remove that device on the account page before using a new code.
const ISSUED_NOT_SAVED: &str = "activation_not_saved";

fn save_issued_credentials(
    vault: &DeviceVault,
    credentials: &DeviceCredentials,
) -> Result<(), ActivationUiError> {
    let first = vault.save_activation(credentials);
    let result = match first {
        // A transient Credential Manager failure gets one more attempt; the tokens are lost after.
        Err(VaultError::Unavailable) => vault.save_activation(credentials),
        other => other,
    };
    result.map_err(issued_not_saved)
}

fn issued_not_saved(_: VaultError) -> ActivationUiError {
    ActivationUiError::new(ISSUED_NOT_SAVED)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{ffi::OsString, time::Duration};

    fn setup_error(setting: Result<String, std::env::VarError>) -> Option<serde_json::Value> {
        Onboarding::from_origin_setting(setting)
            .service
            .err()
            .map(|error| serde_json::to_value(error).expect("serialize UI error"))
    }

    #[test]
    fn missing_or_invalid_cloud_origin_disables_activation_with_a_bounded_code() {
        let missing = setup_error(Err(std::env::VarError::NotPresent));
        assert_eq!(
            missing,
            Some(serde_json::json!({"code": "cloud_unconfigured", "retry_after_s": null}))
        );
        let not_unicode = setup_error(Err(std::env::VarError::NotUnicode(OsString::new())));
        assert_eq!(not_unicode.unwrap()["code"], "cloud_origin_invalid");
        for origin in [
            "http://cloud.example.test",
            "https://cloud.example.test/path",
        ] {
            assert_eq!(
                setup_error(Ok(origin.to_owned())).unwrap()["code"],
                "cloud_origin_invalid"
            );
        }
    }

    #[test]
    fn built_in_origin_applies_only_when_the_environment_has_none() {
        use std::env::VarError::{NotPresent, NotUnicode};
        const BUILT_IN: Option<&str> = Some("https://localhost:8443");
        assert_eq!(
            origin_setting(Err(NotPresent), BUILT_IN),
            Ok("https://localhost:8443".to_owned())
        );
        assert_eq!(
            origin_setting(Ok("https://cloud.example.test".to_owned()), BUILT_IN),
            Ok("https://cloud.example.test".to_owned())
        );
        // A broken setting is reported, never replaced silently.
        assert!(matches!(
            origin_setting(Err(NotUnicode(OsString::new())), BUILT_IN),
            Err(NotUnicode(_))
        ));
        assert_eq!(origin_setting(Err(NotPresent), None), Err(NotPresent));
    }

    #[test]
    fn vault_failure_after_cloud_issued_tokens_reports_a_consumed_code() {
        for error in [
            VaultError::Unavailable,
            VaultError::InvalidRecord,
            VaultError::AlreadyActivated,
        ] {
            let ui = serde_json::to_value(issued_not_saved(error)).expect("serialize UI error");
            assert_eq!(ui["code"], ISSUED_NOT_SAVED, "{error:?}");
        }
    }

    #[test]
    fn https_origin_enables_activation() {
        assert!(setup_error(Ok("https://cloud.example.test".to_owned())).is_none());
    }

    #[test]
    fn device_operation_stays_busy_while_blocking_work_owns_its_permit() {
        let onboarding = Onboarding::from_origin_setting(Err(std::env::VarError::NotPresent));
        let caller = onboarding
            .begin_device_operation()
            .expect("acquire first operation");
        let worker = caller.clone();
        drop(caller);
        assert!(
            matches!(onboarding.begin_device_operation(), Err(error) if error.code == "activation_in_progress")
        );
        drop(worker);
        assert!(onboarding.begin_device_operation().is_ok());
    }

    #[test]
    fn cloud_failures_map_to_ui_codes_without_server_detail() {
        let code = |error| serde_json::to_value(ActivationUiError::from(error)).unwrap();
        assert_eq!(code(ActivationError::CodeRejected)["code"], "code_rejected");
        assert_eq!(
            code(ActivationError::TimedOut)["code"],
            "activation_uncertain"
        );
        assert_eq!(
            code(ActivationError::RateLimited {
                retry_after: Duration::from_secs(30)
            }),
            serde_json::json!({"code": "rate_limited", "retry_after_s": 30})
        );
        assert_eq!(
            serde_json::to_value(ActivationUiError::from(VaultError::InvalidRecord)).unwrap()["code"],
            "vault_failed"
        );
    }
}
