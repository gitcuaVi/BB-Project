//! Token endpoint và revoke endpoint của Google. Lỗi chỉ mang category cố định, không mang
//! body, URL hay token.

use super::{
    AccessToken, AuthorizationCode, ClientConfig, OAuthError, PendingAuthorization, RefreshToken,
    YOUTUBE_READONLY_SCOPE, valid_token,
};
use reqwest::{Client, StatusCode, Url, header};
use serde::Deserialize;
use std::time::Duration;

const GOOGLE_TOKEN_ENDPOINT: &str = "https://oauth2.googleapis.com/token";
const GOOGLE_REVOKE_ENDPOINT: &str = "https://oauth2.googleapis.com/revoke";
const MAX_RESPONSE_BYTES: usize = 16 * 1024;
const MIN_EXPIRES_IN_S: u64 = 60;
const MAX_EXPIRES_IN_S: u64 = 86_400;

/// Kết quả đổi code hoặc refresh. `Debug` không lộ token.
#[derive(Debug)]
pub struct TokenGrant {
    access_token: AccessToken,
    expires_in: Duration,
    refresh_token: Option<RefreshToken>,
}

impl TokenGrant {
    pub fn access_token(&self) -> &AccessToken {
        &self.access_token
    }

    /// Thời hạn tính từ lúc nhận phản hồi; người gọi đo bằng monotonic clock.
    pub fn expires_in(&self) -> Duration {
        self.expires_in
    }

    /// Luôn có sau `exchange`. Sau `refresh` chỉ có khi Google xoay vòng token.
    pub fn refresh_token(&self) -> Option<&RefreshToken> {
        self.refresh_token.as_ref()
    }
}

#[derive(Deserialize)]
struct TokenResponse {
    access_token: String,
    expires_in: u64,
    token_type: String,
    #[serde(default)]
    refresh_token: Option<String>,
    #[serde(default)]
    scope: Option<String>,
}

#[derive(Deserialize)]
struct ErrorResponse {
    error: String,
}

#[derive(Clone)]
pub struct OAuthClient {
    config: ClientConfig,
    token_endpoint: Url,
    revoke_endpoint: Url,
    http: Client,
}

impl std::fmt::Debug for OAuthClient {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("OAuthClient")
            .finish_non_exhaustive()
    }
}

impl OAuthClient {
    pub fn google(config: ClientConfig) -> Result<Self, OAuthError> {
        let token = Url::parse(GOOGLE_TOKEN_ENDPOINT).map_err(|_| OAuthError::InvalidConfig)?;
        let revoke = Url::parse(GOOGLE_REVOKE_ENDPOINT).map_err(|_| OAuthError::InvalidConfig)?;
        Self::build(config, token, revoke, true)
    }

    /// `https_only = false` chỉ dùng cho server giả lập trên loopback trong test.
    pub(crate) fn build(
        config: ClientConfig,
        token_endpoint: Url,
        revoke_endpoint: Url,
        https_only: bool,
    ) -> Result<Self, OAuthError> {
        let http = Client::builder()
            .https_only(https_only)
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .retry(reqwest::retry::never())
            .connect_timeout(Duration::from_secs(5))
            .timeout(Duration::from_secs(15))
            .build()
            .map_err(|_| OAuthError::InvalidConfig)?;
        Ok(Self {
            config,
            token_endpoint,
            revoke_endpoint,
            http,
        })
    }

    /// URL trang đồng ý cho loopback `port`, dùng client ID của client này.
    pub fn begin_authorization(
        &self,
        port: u16,
    ) -> Result<(Url, PendingAuthorization), OAuthError> {
        super::begin_authorization(&self.config, port)
    }

    /// Đổi code lấy token. `pending` bị tiêu thụ nên verifier không dùng lại được.
    pub async fn exchange(
        &self,
        pending: PendingAuthorization,
        code: AuthorizationCode,
    ) -> Result<TokenGrant, OAuthError> {
        let mut form = vec![
            ("grant_type", "authorization_code"),
            ("code", code.expose()),
            ("code_verifier", pending.verifier().expose()),
            ("redirect_uri", pending.redirect_uri()),
        ];
        let grant = self.token_request(&mut form).await?;
        // Thiếu refresh token nghĩa là phiên live sẽ dừng khi access token hết hạn sau ~1 giờ.
        if grant.refresh_token.is_none() {
            return Err(OAuthError::InvalidResponse);
        }
        Ok(grant)
    }

    pub async fn refresh(&self, token: &RefreshToken) -> Result<TokenGrant, OAuthError> {
        let mut form = vec![
            ("grant_type", "refresh_token"),
            ("refresh_token", token.expose()),
        ];
        self.token_request(&mut form).await
    }

    /// Thu hồi quyền ở Google. Token đã vô hiệu cũng tính là thành công.
    pub async fn revoke(&self, token: &RefreshToken) -> Result<(), OAuthError> {
        let response = self
            .http
            .post(self.revoke_endpoint.clone())
            .form(&[("token", token.expose())])
            .send()
            .await
            .map_err(transport_error)?;
        let status = response.status();
        if status.is_success() {
            return Ok(());
        }
        if is_unavailable(status) {
            return Err(OAuthError::Unavailable);
        }
        if status == StatusCode::BAD_REQUEST {
            let body = read_json_body(response).await?;
            let error: ErrorResponse =
                serde_json::from_slice(&body).map_err(|_| OAuthError::InvalidResponse)?;
            if error.error == "invalid_token" {
                return Ok(());
            }
        }
        Err(OAuthError::InvalidResponse)
    }

    async fn token_request<'a>(
        &'a self,
        form: &mut Vec<(&'a str, &'a str)>,
    ) -> Result<TokenGrant, OAuthError> {
        form.push(("client_id", self.config.client_id()));
        if let Some(secret) = self.config.client_secret() {
            form.push(("client_secret", secret.expose()));
        }
        let response = self
            .http
            .post(self.token_endpoint.clone())
            .header(header::ACCEPT, "application/json")
            .form(form.as_slice())
            .send()
            .await
            .map_err(transport_error)?;
        let status = response.status();
        if is_unavailable(status) {
            return Err(OAuthError::Unavailable);
        }
        let body = read_json_body(response).await?;
        if status == StatusCode::OK {
            return parse_grant(&body);
        }
        if !matches!(status, StatusCode::BAD_REQUEST | StatusCode::UNAUTHORIZED) {
            return Err(OAuthError::InvalidResponse);
        }
        let error: ErrorResponse =
            serde_json::from_slice(&body).map_err(|_| OAuthError::InvalidResponse)?;
        Err(match error.error.as_str() {
            "invalid_grant" => OAuthError::InvalidGrant,
            "invalid_client" | "unauthorized_client" => OAuthError::InvalidClient,
            _ => OAuthError::Rejected,
        })
    }
}

fn parse_grant(body: &[u8]) -> Result<TokenGrant, OAuthError> {
    let response: TokenResponse =
        serde_json::from_slice(body).map_err(|_| OAuthError::InvalidResponse)?;
    let refresh_valid = response.refresh_token.as_deref().is_none_or(valid_token);
    if !response.token_type.eq_ignore_ascii_case("bearer")
        || !valid_token(&response.access_token)
        || !refresh_valid
        || !(MIN_EXPIRES_IN_S..=MAX_EXPIRES_IN_S).contains(&response.expires_in)
    {
        return Err(OAuthError::InvalidResponse);
    }
    let has_youtube_scope = response
        .scope
        .as_deref()
        .is_some_and(|scope| scope.split(' ').any(|item| item == YOUTUBE_READONLY_SCOPE));
    if !has_youtube_scope {
        return Err(OAuthError::ScopeNotGranted);
    }
    Ok(TokenGrant {
        access_token: AccessToken(response.access_token),
        expires_in: Duration::from_secs(response.expires_in),
        refresh_token: response.refresh_token.map(RefreshToken),
    })
}

fn is_unavailable(status: StatusCode) -> bool {
    status.is_server_error() || status == StatusCode::TOO_MANY_REQUESTS
}

fn transport_error(error: reqwest::Error) -> OAuthError {
    // reqwest::Error có thể giữ URL; chỉ trả category cố định.
    if error.is_timeout() {
        OAuthError::TimedOut
    } else {
        OAuthError::Unavailable
    }
}

async fn read_json_body(mut response: reqwest::Response) -> Result<Vec<u8>, OAuthError> {
    let is_json = response
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split(';').next())
        .is_some_and(|mime| mime.trim().eq_ignore_ascii_case("application/json"));
    if !is_json
        || response
            .content_length()
            .is_some_and(|size| size > MAX_RESPONSE_BYTES as u64)
    {
        return Err(OAuthError::InvalidResponse);
    }
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(transport_error)? {
        if chunk.len() > MAX_RESPONSE_BYTES - body.len() {
            return Err(OAuthError::InvalidResponse);
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}
