//! OAuth 2.0 cho ứng dụng desktop (Google "installed app"): loopback redirect và PKCE S256.
//!
//! Module chỉ làm giao thức. Mở trình duyệt, nhận redirect trên loopback và lưu refresh token
//! trong credential vault thuộc Studio (09.01b). Token chỉ đi qua native code; `Debug` của mọi
//! kiểu bí mật đều che giá trị và lỗi không mang payload.

mod http;
#[cfg(test)]
mod tests;

pub use http::{OAuthClient, TokenGrant};

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use reqwest::Url;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fmt;

/// Đủ cho `liveBroadcasts.list(mine)` và đọc live chat; không có quyền ghi.
pub const YOUTUBE_READONLY_SCOPE: &str = "https://www.googleapis.com/auth/youtube.readonly";
const GOOGLE_AUTHORIZATION_ENDPOINT: &str = "https://accounts.google.com/o/oauth2/v2/auth";
const MAX_CONFIG_CHARS: usize = 256;
const MAX_CALLBACK_TARGET_CHARS: usize = 8192;
const MAX_CODE_CHARS: usize = 2048;
/// 32 byte → verifier 43 ký tự base64url, mức tối thiểu của RFC 7636 với entropy đầy đủ.
const VERIFIER_BYTES: usize = 32;
const STATE_BYTES: usize = 16;

macro_rules! secret_text {
    ($(#[$meta:meta])* $name:ident) => {
        $(#[$meta])*
        #[derive(Clone, PartialEq, Eq)]
        pub struct $name(String);

        impl $name {
            pub fn expose(&self) -> &str {
                &self.0
            }
        }

        impl fmt::Debug for $name {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str(concat!(stringify!($name), "([redacted])"))
            }
        }
    };
}

secret_text!(
    /// Bearer token ngắn hạn cho YouTube Data API.
    AccessToken
);
secret_text!(
    /// Token dài hạn; chỉ lưu trong credential vault.
    RefreshToken
);
secret_text!(
    /// Mã dùng một lần nhận qua redirect.
    AuthorizationCode
);
secret_text!(
    /// Secret của OAuth client desktop. Google không coi đây là bí mật thật với app cài đặt,
    /// nhưng vẫn không đưa vào log.
    ClientSecret
);
secret_text!(
    /// PKCE verifier; chỉ gửi ở bước đổi code.
    CodeVerifier
);
secret_text!(
    /// Giá trị chống CSRF gắn với một lần đăng nhập.
    AuthorizationState
);

impl AccessToken {
    /// Dựng access token từ giá trị đã nhận, kiểm theo bảng ký tự của bearer token.
    pub fn parse(value: String) -> Result<Self, OAuthError> {
        if valid_token(&value) {
            Ok(Self(value))
        } else {
            Err(OAuthError::InvalidResponse)
        }
    }
}

impl RefreshToken {
    /// Dựng lại token đã đọc từ credential vault.
    pub fn from_vault(value: String) -> Result<Self, OAuthError> {
        if valid_token(&value) {
            Ok(Self(value))
        } else {
            Err(OAuthError::InvalidResponse)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OAuthError {
    /// Client ID/secret không hợp lệ trong cấu hình Studio.
    InvalidConfig,
    /// Người dùng từ chối trên trang đồng ý của Google.
    Denied,
    /// Redirect không mang `state` của lần đăng nhập đang chờ.
    StateMismatch,
    InvalidCallback,
    /// Người dùng bỏ chọn quyền YouTube ở màn hình đồng ý chi tiết.
    ScopeNotGranted,
    /// Code đã dùng/hết hạn hoặc refresh token bị thu hồi/hết hạn: cần kết nối lại.
    InvalidGrant,
    /// Google từ chối client ID/secret.
    InvalidClient,
    /// Google từ chối request vì lý do khác (thường là lỗi lập trình).
    Rejected,
    Unavailable,
    TimedOut,
    InvalidResponse,
    RandomUnavailable,
}

impl OAuthError {
    pub const fn code(self) -> &'static str {
        match self {
            Self::InvalidConfig => "youtube_oauth_invalid_config",
            Self::Denied => "youtube_oauth_denied",
            Self::StateMismatch => "youtube_oauth_state_mismatch",
            Self::InvalidCallback => "youtube_oauth_invalid_callback",
            Self::ScopeNotGranted => "youtube_oauth_scope_not_granted",
            Self::InvalidGrant => "youtube_oauth_invalid_grant",
            Self::InvalidClient => "youtube_oauth_invalid_client",
            Self::Rejected => "youtube_oauth_rejected",
            Self::Unavailable => "youtube_oauth_unavailable",
            Self::TimedOut => "youtube_oauth_timed_out",
            Self::InvalidResponse => "youtube_oauth_invalid_response",
            Self::RandomUnavailable => "youtube_oauth_random_unavailable",
        }
    }

    /// Thử lại cùng thao tác có thể thành công mà không cần người dùng làm gì.
    pub const fn is_retryable(self) -> bool {
        matches!(self, Self::Unavailable | Self::TimedOut)
    }

    /// Phải đăng nhập lại để có refresh token mới.
    pub const fn requires_reconnect(self) -> bool {
        matches!(self, Self::InvalidGrant | Self::ScopeNotGranted)
    }
}

impl fmt::Display for OAuthError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.code())
    }
}

impl std::error::Error for OAuthError {}

#[derive(Debug, Clone)]
pub struct ClientConfig {
    client_id: String,
    client_secret: Option<ClientSecret>,
}

impl ClientConfig {
    pub fn new(client_id: &str, client_secret: Option<&str>) -> Result<Self, OAuthError> {
        if !valid_config_text(client_id) || client_secret.is_some_and(|s| !valid_config_text(s)) {
            return Err(OAuthError::InvalidConfig);
        }
        Ok(Self {
            client_id: client_id.to_owned(),
            client_secret: client_secret.map(|secret| ClientSecret(secret.to_owned())),
        })
    }

    pub(crate) fn client_id(&self) -> &str {
        &self.client_id
    }

    pub(crate) fn client_secret(&self) -> Option<&ClientSecret> {
        self.client_secret.as_ref()
    }
}

/// Một lần đăng nhập đang chờ redirect. Dùng một lần: `OAuthClient::exchange` nhận quyền sở hữu.
#[derive(Debug)]
pub struct PendingAuthorization {
    state: AuthorizationState,
    verifier: CodeVerifier,
    redirect_uri: String,
}

impl PendingAuthorization {
    pub(crate) fn verifier(&self) -> &CodeVerifier {
        &self.verifier
    }

    pub(crate) fn redirect_uri(&self) -> &str {
        &self.redirect_uri
    }

    /// `target` là request-target loopback server nhận được, ví dụ `/?state=…&code=…`.
    pub fn accept_callback(&self, target: &str) -> Result<AuthorizationCode, OAuthError> {
        let params = callback_params(target)?;
        let state = params.get("state").ok_or(OAuthError::StateMismatch)?;
        if !same_secret(state, self.state.expose()) {
            return Err(OAuthError::StateMismatch);
        }
        if let Some(error) = params.get("error") {
            return Err(if error == "access_denied" {
                OAuthError::Denied
            } else {
                OAuthError::InvalidCallback
            });
        }
        let code = params.get("code").ok_or(OAuthError::InvalidCallback)?;
        let valid = (1..=MAX_CODE_CHARS).contains(&code.len())
            && code.bytes().all(|byte| byte.is_ascii_graphic());
        if !valid {
            return Err(OAuthError::InvalidCallback);
        }
        Ok(AuthorizationCode(code.clone()))
    }
}

/// Tạo URL trang đồng ý của Google cho loopback `port`. Trình duyệt mở URL này; Studio giữ
/// `PendingAuthorization` để kiểm redirect.
pub fn begin_authorization(
    config: &ClientConfig,
    port: u16,
) -> Result<(Url, PendingAuthorization), OAuthError> {
    begin_with(config, GOOGLE_AUTHORIZATION_ENDPOINT, port, |buffer| {
        getrandom::fill(buffer).map_err(|_| OAuthError::RandomUnavailable)
    })
}

pub(crate) fn begin_with(
    config: &ClientConfig,
    endpoint: &str,
    port: u16,
    mut random: impl FnMut(&mut [u8]) -> Result<(), OAuthError>,
) -> Result<(Url, PendingAuthorization), OAuthError> {
    if port == 0 {
        return Err(OAuthError::InvalidConfig);
    }
    let mut random_text = |len: usize| -> Result<String, OAuthError> {
        let mut bytes = vec![0; len];
        random(&mut bytes)?;
        Ok(URL_SAFE_NO_PAD.encode(bytes))
    };
    let pending = PendingAuthorization {
        state: AuthorizationState(random_text(STATE_BYTES)?),
        verifier: CodeVerifier(random_text(VERIFIER_BYTES)?),
        redirect_uri: format!("http://127.0.0.1:{port}/"),
    };
    let url = Url::parse_with_params(
        endpoint,
        [
            ("client_id", config.client_id()),
            ("redirect_uri", pending.redirect_uri.as_str()),
            ("response_type", "code"),
            ("scope", YOUTUBE_READONLY_SCOPE),
            ("code_challenge", &code_challenge(pending.verifier.expose())),
            ("code_challenge_method", "S256"),
            ("state", pending.state.expose()),
            // Cần refresh token để chạy cả buổi live mà không đăng nhập lại.
            ("access_type", "offline"),
            ("prompt", "consent"),
        ],
    )
    .map_err(|_| OAuthError::InvalidConfig)?;
    Ok((url, pending))
}

/// RFC 7636 S256: BASE64URL(SHA256(verifier)) không padding.
pub(crate) fn code_challenge(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}

fn callback_params(target: &str) -> Result<HashMap<String, String>, OAuthError> {
    if target.len() > MAX_CALLBACK_TARGET_CHARS
        || !target.starts_with('/')
        || target.starts_with("//")
    {
        return Err(OAuthError::InvalidCallback);
    }
    let url = Url::parse(&format!("http://127.0.0.1{target}"))
        .map_err(|_| OAuthError::InvalidCallback)?;
    if url.path() != "/" || url.fragment().is_some() {
        return Err(OAuthError::InvalidCallback);
    }
    let mut params = HashMap::new();
    for (key, value) in url.query_pairs() {
        let is_tracked = matches!(key.as_ref(), "state" | "code" | "error");
        // Tham số trùng có thể là redirect bị chèn thêm; không đoán bản nào đúng.
        if is_tracked
            && params
                .insert(key.into_owned(), value.into_owned())
                .is_some()
        {
            return Err(OAuthError::InvalidCallback);
        }
    }
    Ok(params)
}

/// So sánh không dừng sớm, để thời gian phản hồi không lộ tiền tố đúng của `state`.
fn same_secret(left: &str, right: &str) -> bool {
    left.len() == right.len()
        && left
            .bytes()
            .zip(right.bytes())
            .fold(0_u8, |diff, (a, b)| diff | (a ^ b))
            == 0
}

fn valid_config_text(value: &str) -> bool {
    (1..=MAX_CONFIG_CHARS).contains(&value.len()) && value.bytes().all(|b| b.is_ascii_graphic())
}

/// Ký tự của bearer token theo RFC 6750; Google dùng tập con của tập này.
pub(crate) fn valid_token(token: &str) -> bool {
    (1..=4096).contains(&token.len())
        && token
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"._~+/=-".contains(&byte))
}
