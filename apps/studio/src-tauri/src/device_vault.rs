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
        let header = match self.entry("active")?.get_secret() {
            Ok(header) => header,
            Err(KeyringError::NoEntry) => return Ok(None),
            Err(_) => return Err(VaultError::Unavailable),
        };
        let [count @ 1..=MAX_CHUNKS] = header.as_slice() else {
            return Err(VaultError::InvalidRecord);
        };
        let mut bundle = Vec::new();
        for index in 0..*count {
            let chunk = self
                .entry(&format!("part-{index}"))?
                .get_secret()
                .map_err(|error| match error {
                    KeyringError::NoEntry => VaultError::InvalidRecord,
                    _ => VaultError::Unavailable,
                })?;
            if chunk.is_empty()
                || chunk.len() > CHUNK_SIZE
                || (index + 1 < *count && chunk.len() != CHUNK_SIZE)
            {
                return Err(VaultError::InvalidRecord);
            }
            bundle.extend(chunk);
        }
        DeviceCredentials::from_vault_bytes(&bundle)
            .map(Some)
            .map_err(|_| VaultError::InvalidRecord)
    }

    pub(crate) fn save_activation(
        &self,
        credentials: &DeviceCredentials,
    ) -> Result<(), VaultError> {
        if self.load()?.is_some() {
            return Err(VaultError::AlreadyActivated);
        }
        let bundle = credentials
            .to_vault_bytes()
            .map_err(|_| VaultError::InvalidRecord)?;
        let chunks = bundle.chunks(CHUNK_SIZE);
        let count = u8::try_from(chunks.len()).map_err(|_| VaultError::InvalidRecord)?;
        if !(1..=MAX_CHUNKS).contains(&count) {
            return Err(VaultError::InvalidRecord);
        }
        // A previous interrupted activation can leave a longer unpublished bundle.
        for index in count..MAX_CHUNKS {
            self.delete(&format!("part-{index}"))?;
        }
        // The host serializes activation. Publish the marker only after every part was saved.
        for (index, chunk) in chunks.enumerate() {
            self.entry(&format!("part-{index}"))?
                .set_secret(chunk)
                .map_err(|_| VaultError::Unavailable)?;
        }
        self.entry("active")?
            .set_secret(&[count])
            .map_err(|_| VaultError::Unavailable)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn fixture_vault() -> Result<DeviceVault, VaultError> {
        let serial = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| VaultError::Unavailable)?
            .as_nanos();
        DeviceVault::new(&format!(
            "https://fixture-{}-{serial}.test.invalid",
            std::process::id()
        ))
    }

    struct FixtureVault(DeviceVault);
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
        let vault = FixtureVault(fixture_vault().expect("test vault"));
        let mut fixture: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../contracts/fixtures/device-token-response/valid/studio-scopes.json"
        ))
        .expect("token fixture");
        fixture["message"]["access_token"] = "A".repeat(4096).into();
        fixture["message"]["refresh_token"] = "B".repeat(4096).into();
        let bytes = serde_json::to_vec(&fixture["message"]).expect("encode test fixture");
        let credentials = DeviceCredentials::from_vault_bytes(&bytes).expect("valid fixture");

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
        let reopened = DeviceVault {
            store: Store::new().expect("reopen store"),
            prefix: vault.0.prefix.clone(),
        };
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
}
