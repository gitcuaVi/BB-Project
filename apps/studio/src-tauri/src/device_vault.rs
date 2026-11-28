use keyring_core::{Entry, Error as KeyringError, api::CredentialStoreApi};
use live_quiz_studio_runtime::device_activation::DeviceCredentials;
use std::{collections::HashMap, sync::Arc};
use windows_native_keyring_store::Store;

const CHUNK_SIZE: usize = 2048;
const MAX_CHUNKS: u8 = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum VaultError {
    Unavailable,
    InvalidRecord,
    AlreadyActivated,
    ActivationRequired,
}

enum VaultMarker {
    Active(u8),
    RefreshPending(u8),
}

#[derive(Clone)]
pub(crate) struct DeviceVault {
    store: Arc<Store>,
    prefix: String,
}

impl DeviceVault {
    pub(crate) fn new(origin: &str) -> Result<Self, VaultError> {
        Ok(Self {
            store: Store::new().map_err(|_| VaultError::Unavailable)?,
            prefix: format!("com.livequizstudio.desktop/device-v1/{origin}"),
        })
    }

    fn entry(&self, name: &str) -> Result<Entry, VaultError> {
        let target = format!("{}/{name}", self.prefix);
        let modifiers = HashMap::from([("target", target.as_str()), ("persistence", "Local")]);
        self.store
            .build("Live Quiz Studio", "device", Some(&modifiers))
            .map_err(|_| VaultError::Unavailable)
    }

    fn delete(&self, name: &str) -> Result<(), VaultError> {
        match self.entry(name)?.delete_credential() {
            Ok(()) | Err(KeyringError::NoEntry) => Ok(()),
            Err(_) => Err(VaultError::Unavailable),
        }
    }

    pub(crate) fn load(&self) -> Result<Option<DeviceCredentials>, VaultError> {
        match self.marker()? {
            Some(VaultMarker::Active(count)) => self.read_parts(count).map(Some),
            Some(VaultMarker::RefreshPending(_)) => Err(VaultError::ActivationRequired),
            None => Ok(None),
        }
    }

    fn marker(&self) -> Result<Option<VaultMarker>, VaultError> {
        let header = match self.entry("active")?.get_secret() {
            Ok(header) => header,
            Err(KeyringError::NoEntry) => return Ok(None),
            Err(_) => return Err(VaultError::Unavailable),
        };
        match header.as_slice() {
            [count @ 1..=MAX_CHUNKS] => Ok(Some(VaultMarker::Active(*count))),
            [0, count @ 1..=MAX_CHUNKS] => Ok(Some(VaultMarker::RefreshPending(*count))),
            _ => Err(VaultError::InvalidRecord),
        }
    }

    fn read_parts(&self, count: u8) -> Result<DeviceCredentials, VaultError> {
        let mut bundle = Vec::new();
        for index in 0..count {
            let chunk = self
                .entry(&format!("part-{index}"))?
                .get_secret()
                .map_err(|error| match error {
                    KeyringError::NoEntry => VaultError::InvalidRecord,
                    _ => VaultError::Unavailable,
                })?;
            if chunk.is_empty()
                || chunk.len() > CHUNK_SIZE
                || (index + 1 < count && chunk.len() != CHUNK_SIZE)
            {
                return Err(VaultError::InvalidRecord);
            }
            bundle.extend(chunk);
        }
        DeviceCredentials::from_vault_bytes(&bundle).map_err(|_| VaultError::InvalidRecord)
    }

    pub(crate) fn save_activation(
        &self,
        credentials: &DeviceCredentials,
    ) -> Result<(), VaultError> {
        if matches!(self.marker()?, Some(VaultMarker::Active(_))) {
            return Err(VaultError::AlreadyActivated);
        }
        self.write_parts_and_publish(credentials)
    }

    /// The host serializes device operations. Publish this before sending the one-use refresh token.
    pub(crate) fn begin_refresh(&self) -> Result<(), VaultError> {
        match self.marker()? {
            Some(VaultMarker::Active(count)) => self.set_marker(&[0, count]),
            _ => Err(VaultError::ActivationRequired),
        }
    }

    /// The caller has definite confirmation that Cloud left the previous token untouched.
    pub(crate) fn restore_rate_limited_refresh(&self) -> Result<(), VaultError> {
        let Some(VaultMarker::RefreshPending(count)) = self.marker()? else {
            return Err(VaultError::InvalidRecord);
        };
        self.set_marker(&[count])
    }

    pub(crate) fn save_refresh(&self, credentials: &DeviceCredentials) -> Result<(), VaultError> {
        if !matches!(self.marker()?, Some(VaultMarker::RefreshPending(_))) {
            return Err(VaultError::InvalidRecord);
        }
        self.write_parts_and_publish(credentials)
    }

    fn write_parts_and_publish(&self, credentials: &DeviceCredentials) -> Result<(), VaultError> {
        let bundle = credentials
            .to_vault_bytes()
            .map_err(|_| VaultError::InvalidRecord)?;
        let chunks = bundle.chunks(CHUNK_SIZE);
        let count = u8::try_from(chunks.len()).map_err(|_| VaultError::InvalidRecord)?;
        if !(1..=MAX_CHUNKS).contains(&count) {
            return Err(VaultError::InvalidRecord);
        }
        // An interrupted write or a previous bundle can leave unused parts.
        for index in count..MAX_CHUNKS {
            self.delete(&format!("part-{index}"))?;
        }
        for (index, chunk) in chunks.enumerate() {
            self.entry(&format!("part-{index}"))?
                .set_secret(chunk)
                .map_err(|_| VaultError::Unavailable)?;
        }
        self.set_marker(&[count])
    }

    fn set_marker(&self, marker: &[u8]) -> Result<(), VaultError> {
        self.entry("active")?
            .set_secret(marker)
            .map_err(|_| VaultError::Unavailable)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::{
        sync::{
            Mutex, MutexGuard, PoisonError,
            atomic::{AtomicUsize, Ordering},
        },
        time::{SystemTime, UNIX_EPOCH},
    };

    static FIXTURE_SERIAL: AtomicUsize = AtomicUsize::new(0);
    static WINDOWS_VAULT_TESTS: Mutex<()> = Mutex::new(());

    fn fixture_vault() -> Result<DeviceVault, VaultError> {
        let serial = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| VaultError::Unavailable)?
            .as_nanos();
        let sequence = FIXTURE_SERIAL.fetch_add(1, Ordering::Relaxed);
        DeviceVault::new(&format!(
            "https://fixture-{}-{serial}-{sequence}.test.invalid",
            std::process::id()
        ))
    }

    pub(crate) struct FixtureVault(
        pub(crate) DeviceVault,
        #[allow(dead_code)] MutexGuard<'static, ()>,
    );

    impl FixtureVault {
        pub(crate) fn new() -> Self {
            // The Windows vault used by these integration tests exhibits inconsistent reads
            // under concurrent fixture writes, even when target names differ.
            let guard = WINDOWS_VAULT_TESTS
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            Self(fixture_vault().expect("test vault"), guard)
        }

        pub(crate) fn reopen(&self) -> DeviceVault {
            DeviceVault {
                store: Store::new().expect("reopen store"),
                prefix: self.0.prefix.clone(),
            }
        }
    }

    pub(crate) fn device_credentials(
        device_id: &str,
        token_bytes: (char, char),
        len: usize,
    ) -> DeviceCredentials {
        let mut fixture: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../contracts/fixtures/device-token-response/valid/studio-scopes.json"
        ))
        .expect("token fixture");
        let (access, refresh) = token_bytes;
        fixture["message"]["device_id"] = device_id.into();
        fixture["message"]["access_token"] = access.to_string().repeat(len).into();
        fixture["message"]["refresh_token"] = refresh.to_string().repeat(len).into();
        let bytes = serde_json::to_vec(&fixture["message"]).expect("encode test fixture");
        DeviceCredentials::from_vault_bytes(&bytes).expect("valid fixture")
    }

    impl Drop for FixtureVault {
        fn drop(&mut self) {
            for name in std::iter::once("active".to_owned())
                .chain((0..MAX_CHUNKS).map(|index| format!("part-{index}")))
            {
                if self.0.delete(&name).is_err() {
                    eprintln!("Could not clean up a test credential in Windows Credential Manager");
                }
            }
        }
    }

    #[test]
    fn persists_supported_token_sizes_and_commits_after_all_parts() {
        let vault = FixtureVault::new();
        let credentials = device_credentials("fixture-device", ('A', 'B'), 4096);

        vault
            .0
            .entry("part-0")
            .expect("staging entry")
            .set_secret(b"uncommitted")
            .expect("stage bytes");
        let orphan = vault.0.entry("part-5").expect("unpublished tail entry");
        orphan
            .set_secret(b"unpublished tail")
            .expect("stage a longer prior bundle");
        assert!(vault.0.load().expect("read inactive store").is_none());
        vault
            .0
            .save_activation(&credentials)
            .expect("commit credential bundle");
        assert!(matches!(orphan.get_secret(), Err(KeyringError::NoEntry)));
        let reopened = vault.reopen();
        let saved = reopened
            .load()
            .expect("read active record")
            .expect("activation exists");
        assert_eq!(saved.device_id(), credentials.device_id());
        assert!(saved.expose_access_token() == credentials.expose_access_token());
        assert!(saved.expose_refresh_token() == credentials.expose_refresh_token());
        assert_eq!(
            reopened.save_activation(&credentials),
            Err(VaultError::AlreadyActivated)
        );
    }

    #[test]
    fn interrupted_multi_part_refresh_blocks_reuse_and_allows_new_activation() {
        let vault = FixtureVault::new();
        let original = device_credentials("original-device", ('A', 'B'), 4096);
        vault
            .0
            .save_activation(&original)
            .expect("initial activation");
        vault.0.begin_refresh().expect("record pending refresh");
        // Simulate termination after overwriting the first part of the retired bundle.
        vault
            .0
            .entry("part-0")
            .expect("part entry")
            .set_secret(b"partial replacement")
            .expect("stage new part");

        let reopened = vault.reopen();
        assert!(matches!(
            reopened.load(),
            Err(VaultError::ActivationRequired)
        ));
        assert_eq!(
            reopened.begin_refresh(),
            Err(VaultError::ActivationRequired)
        );

        let replacement = device_credentials("replacement-device", ('C', 'D'), 64);
        reopened
            .save_activation(&replacement)
            .expect("reactivation");
        let loaded = vault
            .reopen()
            .load()
            .expect("read after restart")
            .expect("active device");
        assert_eq!(loaded.device_id(), replacement.device_id());
        assert!(loaded.expose_refresh_token() == replacement.expose_refresh_token());
        assert!(matches!(
            vault
                .0
                .entry("part-1")
                .expect("old part entry")
                .get_secret(),
            Err(KeyringError::NoEntry)
        ));
    }
}
