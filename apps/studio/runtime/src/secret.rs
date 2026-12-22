//! Write-only secret management. The UI can store and revoke a secret but never read it back.

use live_quiz_connector_youtube::oauth::RefreshToken;
use live_quiz_obs_integration::ObsPassword;
use serde::{Deserialize, Serialize};
use std::fmt;

const OPENAI_PREFIX: &str = "sk-";
const OPENAI_MIN_LEN: usize = 20;
const OPENAI_MAX_LEN: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SecretKind {
    // snake_case would split brand names (`open_ai_api_key`); the shell sends `storage_name`.
    #[serde(rename = "openai_api_key")]
    OpenAiApiKey,
    /// Written only by the native YouTube connection flow (09.01b), never typed in the UI.
    YoutubeRefreshToken,
    /// Password of the OBS WebSocket server (11.05). Typed once, never shown again.
    #[serde(rename = "obs_websocket_password")]
    ObsWebSocketPassword,
}

impl SecretKind {
    pub const ALL: [Self; 3] = [
        Self::OpenAiApiKey,
        Self::YoutubeRefreshToken,
        Self::ObsWebSocketPassword,
    ];

    pub const fn storage_name(self) -> &'static str {
        match self {
            Self::OpenAiApiKey => "openai_api_key",
            Self::YoutubeRefreshToken => "youtube_refresh_token",
            Self::ObsWebSocketPassword => "obs_websocket_password",
        }
    }

    /// Whether the person can paste this secret into the Studio window. Tokens issued by a
    /// platform are stored and revoked by the connection flow that owns them.
    pub const fn is_user_entered(self) -> bool {
        matches!(self, Self::OpenAiApiKey | Self::ObsWebSocketPassword)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecretError {
    Invalid,
    Unavailable,
}

impl SecretError {
    pub const fn code(self) -> &'static str {
        match self {
            Self::Invalid => "secret_invalid",
            Self::Unavailable => "secret_unavailable",
        }
    }
}

impl fmt::Display for SecretError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.code())
    }
}

impl std::error::Error for SecretError {}

/// A validated secret. It has no `Display` or `Serialize` implementation and `Debug` hides it.
pub struct SecretValue(String);

impl SecretValue {
    pub fn parse(kind: SecretKind, input: &str) -> Result<Self, SecretError> {
        let value = input.trim();
        let valid = match kind {
            SecretKind::OpenAiApiKey => {
                value.starts_with(OPENAI_PREFIX)
                    && (OPENAI_MIN_LEN..=OPENAI_MAX_LEN).contains(&value.len())
                    && value.bytes().all(|byte| byte.is_ascii_graphic())
            }
            SecretKind::YoutubeRefreshToken => RefreshToken::from_vault(value.to_owned()).is_ok(),
            SecretKind::ObsWebSocketPassword => {
                ObsPassword::new(value).is_ok() && !value.chars().any(char::is_control)
            }
        };
        if valid {
            Ok(Self(value.to_owned()))
        } else {
            Err(SecretError::Invalid)
        }
    }

    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for SecretValue {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("SecretValue([redacted])")
    }
}

/// Storage behind the secret service. Implementations are synchronous and thread-safe.
pub trait SecretStore: Send + Sync {
    fn is_configured(&self, kind: SecretKind) -> Result<bool, SecretError>;
    /// For native code only. No command hands the value to the WebView.
    fn read(&self, kind: SecretKind) -> Result<Option<SecretValue>, SecretError>;
    fn put(&self, kind: SecretKind, value: &SecretValue) -> Result<(), SecretError>;
    /// Removing a missing secret succeeds.
    fn delete(&self, kind: SecretKind) -> Result<(), SecretError>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct SecretStatus {
    pub kind: SecretKind,
    pub is_configured: bool,
}

#[derive(Debug)]
pub struct SecretService<S> {
    store: S,
}

impl<S: SecretStore> SecretService<S> {
    pub const fn new(store: S) -> Self {
        Self { store }
    }

    pub fn statuses(&self) -> Result<Vec<SecretStatus>, SecretError> {
        SecretKind::ALL
            .into_iter()
            .map(|kind| {
                Ok(SecretStatus {
                    kind,
                    is_configured: self.store.is_configured(kind)?,
                })
            })
            .collect()
    }

    /// Stores or replaces the secret and returns fresh statuses without the value.
    pub fn save(&self, kind: SecretKind, input: &str) -> Result<Vec<SecretStatus>, SecretError> {
        if !kind.is_user_entered() {
            return Err(SecretError::Invalid);
        }
        let value = SecretValue::parse(kind, input)?;
        self.store.put(kind, &value)?;
        self.statuses()
    }

    pub fn revoke(&self, kind: SecretKind) -> Result<Vec<SecretStatus>, SecretError> {
        if !kind.is_user_entered() {
            return Err(SecretError::Invalid);
        }
        self.store.delete(kind)?;
        self.statuses()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{collections::HashMap, error::Error, sync::Mutex};

    type TestResult = Result<(), Box<dyn Error>>;
    const KEY: &str = "sk-proj-abcdefghijklmnopqrstuvwxyz0123456789";
    const KIND: SecretKind = SecretKind::OpenAiApiKey;

    #[test]
    fn the_shell_and_the_store_use_the_same_name_for_each_secret() -> TestResult {
        for kind in SecretKind::ALL {
            let wire = serde_json::to_value(kind)?;
            assert_eq!(wire, kind.storage_name());
            assert_eq!(serde_json::from_value::<SecretKind>(wire)?, kind);
        }
        let shell = include_str!("../../shell/secrets.js");
        assert!(shell.contains(&format!("const KIND = \"{}\";", KIND.storage_name())));
        Ok(())
    }

    #[derive(Default)]
    struct MemoryStore {
        values: Mutex<HashMap<&'static str, String>>,
        fail: bool,
    }

    impl MemoryStore {
        fn stored(&self) -> Result<Option<String>, SecretError> {
            let values = self.values.lock().map_err(|_| SecretError::Unavailable)?;
            Ok(values.get(KIND.storage_name()).cloned())
        }
    }

    impl SecretStore for MemoryStore {
        fn is_configured(&self, kind: SecretKind) -> Result<bool, SecretError> {
            let values = self.values.lock().map_err(|_| SecretError::Unavailable)?;
            Ok(values.contains_key(kind.storage_name()))
        }

        fn read(&self, kind: SecretKind) -> Result<Option<SecretValue>, SecretError> {
            let values = self.values.lock().map_err(|_| SecretError::Unavailable)?;
            values
                .get(kind.storage_name())
                .map(|stored| SecretValue::parse(kind, stored))
                .transpose()
        }

        fn put(&self, kind: SecretKind, value: &SecretValue) -> Result<(), SecretError> {
            if self.fail {
                return Err(SecretError::Unavailable);
            }
            let mut values = self.values.lock().map_err(|_| SecretError::Unavailable)?;
            values.insert(kind.storage_name(), value.expose().to_owned());
            Ok(())
        }

        fn delete(&self, kind: SecretKind) -> Result<(), SecretError> {
            let mut values = self.values.lock().map_err(|_| SecretError::Unavailable)?;
            values.remove(kind.storage_name());
            Ok(())
        }
    }

    #[test]
    fn rejects_values_that_are_not_openai_keys() {
        let too_long = format!("sk-{}", "a".repeat(OPENAI_MAX_LEN));
        for input in [
            "",
            "sk-short",
            "pk-proj-abcdefghijklmnopqrstuvwxyz0123456789",
            "sk-proj-abcdefghijklmnop qrstuvwxyz0123456789",
            "sk-proj-abcdefghijklmnopqrstuvwxyz\n0123456789",
            "sk-proj-abcdefghijklmnopqrstuvwxyz0123456789é",
            too_long.as_str(),
        ] {
            assert!(
                matches!(SecretValue::parse(KIND, input), Err(SecretError::Invalid)),
                "{input:?}"
            );
        }
    }

    #[test]
    fn trims_surrounding_whitespace_and_hides_the_value_in_debug() -> TestResult {
        let value = SecretValue::parse(KIND, &format!("  {KEY}\r\n"))?;
        assert_eq!(value.expose(), KEY);
        assert!(!format!("{value:?}").contains("abcdef"));
        Ok(())
    }

    #[test]
    fn saves_replaces_and_revokes_without_returning_the_value() -> TestResult {
        let service = SecretService::new(MemoryStore::default());
        let status = |is_configured| {
            vec![
                SecretStatus {
                    kind: KIND,
                    is_configured,
                },
                SecretStatus {
                    kind: SecretKind::YoutubeRefreshToken,
                    is_configured: false,
                },
                SecretStatus {
                    kind: SecretKind::ObsWebSocketPassword,
                    is_configured: false,
                },
            ]
        };
        assert_eq!(service.statuses()?, status(false));
        assert!(service.save(KIND, KEY)?[0].is_configured);
        let replacement = format!("{KEY}-replacement");
        assert!(service.save(KIND, &replacement)?[0].is_configured);
        assert_eq!(service.store.stored()?, Some(replacement));
        assert_eq!(service.revoke(KIND)?, status(false));
        assert_eq!(service.revoke(KIND)?, status(false));
        Ok(())
    }

    #[test]
    fn platform_tokens_cannot_be_written_or_revoked_through_the_ui_service() -> TestResult {
        let service = SecretService::new(MemoryStore::default());
        let kind = SecretKind::YoutubeRefreshToken;
        service
            .store
            .put(kind, &SecretValue::parse(kind, "1//refresh-token_value")?)?;
        assert_eq!(
            service.save(kind, "1//other-token"),
            Err(SecretError::Invalid)
        );
        assert_eq!(service.revoke(kind), Err(SecretError::Invalid));
        assert!(service.statuses()?[1].is_configured);
        assert_eq!(
            service
                .store
                .read(kind)?
                .map(|value| value.expose().to_owned()),
            Some("1//refresh-token_value".to_owned())
        );
        assert_eq!(
            SecretKind::YoutubeRefreshToken.storage_name(),
            "youtube_refresh_token"
        );
        Ok(())
    }

    #[test]
    fn obs_passwords_are_user_entered_and_bounded() -> TestResult {
        let kind = SecretKind::ObsWebSocketPassword;
        assert!(kind.is_user_entered());
        assert_eq!(kind.storage_name(), "obs_websocket_password");
        assert_eq!(
            SecretValue::parse(kind, "  p@ss w0rd ")?.expose(),
            "p@ss w0rd"
        );
        for input in ["", "   ", "line\nbreak", "tab\there", &"a".repeat(1025)] {
            assert!(matches!(
                SecretValue::parse(kind, input),
                Err(SecretError::Invalid)
            ));
        }
        let service = SecretService::new(MemoryStore::default());
        assert!(service.save(kind, "hunter2hunter2")?[2].is_configured);
        assert!(!service.revoke(kind)?[2].is_configured);
        Ok(())
    }

    #[test]
    fn refresh_tokens_follow_the_oauth_token_alphabet() {
        let kind = SecretKind::YoutubeRefreshToken;
        assert!(SecretValue::parse(kind, "1//0gAbC-d_e.f~g+h/i=").is_ok());
        for input in ["", "has space", "line\nbreak", "é", &"a".repeat(4097)] {
            assert!(matches!(
                SecretValue::parse(kind, input),
                Err(SecretError::Invalid)
            ));
        }
    }

    #[test]
    fn invalid_input_and_store_failure_leave_the_existing_secret_untouched() -> TestResult {
        let service = SecretService::new(MemoryStore::default());
        service.save(KIND, KEY)?;
        assert_eq!(service.save(KIND, "nope"), Err(SecretError::Invalid));
        assert_eq!(service.store.stored()?.as_deref(), Some(KEY));
        let failing = SecretService::new(MemoryStore {
            fail: true,
            ..MemoryStore::default()
        });
        assert_eq!(failing.save(KIND, KEY), Err(SecretError::Unavailable));
        assert_eq!(SecretError::Unavailable.code(), "secret_unavailable");
        Ok(())
    }
}
