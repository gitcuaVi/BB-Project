use keyring_core::{Entry, Error as KeyringError, api::CredentialStoreApi};
use live_quiz_studio_runtime::{
    StudioMode,
    secret::{SecretError, SecretKind, SecretService, SecretStatus, SecretStore, SecretValue},
};
use std::{collections::HashMap, sync::Arc};
use tauri::{AppHandle, Manager};
use windows_native_keyring_store::Store;

const SERVICE: &str = "Live Quiz Studio";
const USER: &str = "secret";

pub(crate) struct CredentialManagerSecrets {
    store: Arc<Store>,
    prefix: String,
}

impl CredentialManagerSecrets {
    /// Simulator and live profiles use different entries so a test profile never reads or
    /// removes a real key.
    pub(crate) fn new(mode: StudioMode) -> Result<Self, SecretError> {
        let profile = if mode.is_simulator() {
            "simulator"
        } else {
            "live"
        };
        Ok(Self {
            store: Store::new().map_err(|_| SecretError::Unavailable)?,
            prefix: format!("com.livequizstudio.desktop/secret-v1/{profile}"),
        })
    }

    fn entry(&self, kind: SecretKind) -> Result<Entry, SecretError> {
        let target = format!("{}/{}", self.prefix, kind.storage_name());
        let modifiers = HashMap::from([("target", target.as_str()), ("persistence", "Local")]);
        self.store
            .build(SERVICE, USER, Some(&modifiers))
            .map_err(|_| SecretError::Unavailable)
    }
}

impl SecretStore for CredentialManagerSecrets {
    fn is_configured(&self, kind: SecretKind) -> Result<bool, SecretError> {
        match self.entry(kind)?.get_secret() {
            Ok(_) => Ok(true),
            Err(KeyringError::NoEntry) => Ok(false),
            Err(_) => Err(SecretError::Unavailable),
        }
    }

    fn read(&self, kind: SecretKind) -> Result<Option<SecretValue>, SecretError> {
        match self.entry(kind)?.get_secret() {
            Ok(bytes) => {
                let text = String::from_utf8(bytes).map_err(|_| SecretError::Invalid)?;
                SecretValue::parse(kind, &text).map(Some)
            }
            Err(KeyringError::NoEntry) => Ok(None),
            Err(_) => Err(SecretError::Unavailable),
        }
    }

    fn put(&self, kind: SecretKind, value: &SecretValue) -> Result<(), SecretError> {
        self.entry(kind)?
            .set_secret(value.expose().as_bytes())
            .map_err(|_| SecretError::Unavailable)
    }

    fn delete(&self, kind: SecretKind) -> Result<(), SecretError> {
        match self.entry(kind)?.delete_credential() {
            Ok(()) | Err(KeyringError::NoEntry) => Ok(()),
            Err(_) => Err(SecretError::Unavailable),
        }
    }
}

fn service(app: &AppHandle) -> Result<SecretService<CredentialManagerSecrets>, &'static str> {
    let mode = *app.state::<StudioMode>();
    CredentialManagerSecrets::new(mode)
        .map(SecretService::new)
        .map_err(SecretError::code)
}

/// Runs the blocking Credential Manager calls off the async runtime.
async fn run<T: Send + 'static>(
    app: AppHandle,
    work: impl FnOnce(SecretService<CredentialManagerSecrets>) -> Result<T, SecretError>
    + Send
    + 'static,
) -> Result<T, &'static str> {
    tauri::async_runtime::spawn_blocking(move || work(service(&app)?).map_err(SecretError::code))
        .await
        .map_err(|_| SecretError::Unavailable.code())?
}

#[tauri::command]
pub(crate) async fn secret_status(app: AppHandle) -> Result<Vec<SecretStatus>, &'static str> {
    run(app, |secrets| secrets.statuses()).await
}

#[tauri::command]
pub(crate) async fn save_secret(
    app: AppHandle,
    kind: SecretKind,
    value: String,
) -> Result<Vec<SecretStatus>, &'static str> {
    run(app, move |secrets| secrets.save(kind, &value)).await
}

#[tauri::command]
pub(crate) async fn revoke_secret(
    app: AppHandle,
    kind: SecretKind,
) -> Result<Vec<SecretStatus>, &'static str> {
    run(app, move |secrets| secrets.revoke(kind)).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    // Windows Credential Manager tests are serialized like the device vault tests.
    static SERIAL: Mutex<()> = Mutex::new(());
    const KEY: &str = "sk-proj-abcdefghijklmnopqrstuvwxyz0123456789";

    #[test]
    fn persists_across_reopen_and_keeps_profiles_apart() {
        let _guard = SERIAL
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        // A unique suffix keeps the test away from any real key on this machine.
        let unique = format!("fixture-{}", std::process::id());
        let fixture = |mode| {
            let secrets = CredentialManagerSecrets::new(mode).expect("store");
            let prefix = format!("{}/{unique}", secrets.prefix);
            CredentialManagerSecrets { prefix, ..secrets }
        };
        let kind = SecretKind::OpenAiApiKey;
        let service = SecretService::new(fixture(StudioMode::Live));
        service.save(kind, KEY).expect("save");
        assert!(
            fixture(StudioMode::Live)
                .is_configured(kind)
                .expect("reopen")
        );
        assert!(
            !fixture(StudioMode::Simulator)
                .is_configured(kind)
                .expect("simulator read")
        );
        assert!(!service.revoke(kind).expect("revoke")[0].is_configured);
        assert!(
            !fixture(StudioMode::Live)
                .is_configured(kind)
                .expect("after revoke")
        );
    }
}
