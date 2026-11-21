//! Opaque voice IDs và canonical HTTP job key (voice playback v1).
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use live_quiz_domain::{ValidationError, ids::MAX_ID_CHARS};
use std::fmt;

const MIN_JOB_KEY_CHARS: usize = 2;
const MAX_JOB_KEY_CHARS: usize = 1366;

macro_rules! voice_opaque_id {
    ($(#[$meta:meta])* $name:ident, $field:literal) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq, Eq, Hash)]
        pub struct $name(String);
        impl $name {
            pub fn new(value: impl Into<String>) -> Result<Self, ValidationError> {
                let value = value.into();
                if value.is_empty() {
                    return Err(ValidationError::Empty { field: $field });
                }
                if value.chars().count() > MAX_ID_CHARS {
                    return Err(ValidationError::TooLong {
                        field: $field,
                        max_chars: MAX_ID_CHARS,
                    });
                }
                Ok(Self(value))
            }
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }
        impl fmt::Display for $name {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str(&self.0)
            }
        }
    };
}
voice_opaque_id!(
    /// `voice_job_id` opaque; có thể chứa `/`, `..`, `%` hoặc Unicode, không bao giờ là path.
    VoiceJobId,
    "voice_job_id"
);
voice_opaque_id!(
    /// Overlay client đã authenticate; chỉ lấy từ authenticator, không tin `client_id` trong body.
    OverlayClientId,
    "client_id"
);

impl VoiceJobId {
    /// Canonical unpadded base64url của UTF-8 ID, dùng cho path `/voice/{job_key}`.
    pub fn job_key(&self) -> String {
        URL_SAFE_NO_PAD.encode(self.0.as_bytes())
    }
    /// Decode, re-encode phải đúng key gốc, rồi validate opaque ID. `None` nghĩa là malformed (400).
    pub fn from_job_key(key: &str) -> Option<Self> {
        let length_ok = (MIN_JOB_KEY_CHARS..=MAX_JOB_KEY_CHARS).contains(&key.len());
        let alphabet_ok = key
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-');
        if !length_ok || !alphabet_ok {
            return None;
        }
        let bytes = URL_SAFE_NO_PAD.decode(key).ok()?;
        if URL_SAFE_NO_PAD.encode(&bytes) != key {
            return None;
        }
        Self::new(String::from_utf8(bytes).ok()?).ok()
    }
}
