//! Xác thực OBS WebSocket v5: `base64(sha256(base64(sha256(password + salt)) + challenge))`.
use crate::error::ObsError;
use base64::{Engine, engine::general_purpose::STANDARD};
use sha2::{Digest, Sha256};
use std::fmt;

const MAX_PASSWORD_BYTES: usize = 1024;

/// Mật khẩu OBS WebSocket. `Debug` không in giá trị.
#[derive(Clone, PartialEq, Eq)]
pub struct ObsPassword(String);

impl ObsPassword {
    pub fn new(value: impl Into<String>) -> Result<Self, ObsError> {
        let value = value.into();
        if value.is_empty() || value.len() > MAX_PASSWORD_BYTES {
            return Err(ObsError::InvalidConfiguration);
        }
        Ok(Self(value))
    }
}

impl fmt::Debug for ObsPassword {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ObsPassword(<redacted>)")
    }
}

pub(crate) fn authentication_string(password: &ObsPassword, salt: &str, challenge: &str) -> String {
    let secret = STANDARD.encode(Sha256::digest(format!("{}{salt}", password.0)));
    STANDARD.encode(Sha256::digest(format!("{secret}{challenge}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_an_independent_computation_and_depends_on_every_input() -> Result<(), ObsError> {
        let password = ObsPassword::new("supersecretpassword")?;
        let expected = {
            let first = Sha256::digest(b"supersecretpasswordsalt-1");
            let secret = STANDARD.encode(first);
            STANDARD.encode(Sha256::digest(format!("{secret}challenge-1").as_bytes()))
        };
        assert_eq!(
            authentication_string(&password, "salt-1", "challenge-1"),
            expected
        );
        let other_salt = authentication_string(&password, "salt-2", "challenge-1");
        let other_challenge = authentication_string(&password, "salt-1", "challenge-2");
        assert_ne!(other_salt, expected);
        assert_ne!(other_challenge, expected);
        Ok(())
    }

    #[test]
    fn password_is_bounded_and_never_printed() {
        assert!(ObsPassword::new("").is_err());
        assert!(ObsPassword::new("x".repeat(MAX_PASSWORD_BYTES + 1)).is_err());
        let printed = format!("{:?}", ObsPassword::new("hunter2"));
        assert!(!printed.contains("hunter2"));
    }
}
