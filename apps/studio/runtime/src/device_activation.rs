//! Cloud device activation. Credentials stay on the native side of Studio.

use live_quiz_connector_core::UtcTimestamp;
use reqwest::{Client, StatusCode, Url, header};
use serde::{Deserialize, Serialize};
use std::{fmt, time::Duration};

const MAX_RESPONSE_BYTES: usize = 64 * 1024;
const ACTIVATION_PATH: &str = "/v1/devices/activate";
const REFRESH_PATH: &str = "/v1/auth/token/refresh";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivationError {
    InvalidCloudOrigin,
    InvalidCode,
    InvalidDeviceName,
    InvalidStudioVersion,
    Transport,
    TimedOut,
    CodeRejected,
    UnsupportedStudio,
    RateLimited { retry_after: Duration },
    CloudUnavailable { status: u16 },
    UnexpectedStatus { status: u16 },
    InvalidResponse,
}

impl fmt::Display for ActivationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidCloudOrigin => f.write_str("Cloud activation requires an HTTPS origin"),
            Self::InvalidCode => f.write_str("Invalid activation code format"),
            Self::InvalidDeviceName => f.write_str("Device name must contain 1–100 characters"),
            Self::InvalidStudioVersion => f.write_str("Invalid Studio release version"),
            Self::Transport => f.write_str("Could not communicate with Cloud activation"),
            Self::TimedOut => f.write_str("Cloud activation request timed out"),
            Self::CodeRejected => {
                f.write_str("Activation code is invalid, expired or already used")
            }
            Self::UnsupportedStudio => f.write_str("Cloud requires a newer Studio release"),
            Self::RateLimited { retry_after } => write!(
                f,
                "Cloud activation is rate limited for {} seconds",
                retry_after.as_secs()
            ),
            Self::CloudUnavailable { status } | Self::UnexpectedStatus { status } => {
                write!(f, "Cloud activation returned HTTP {status}")
            }
            Self::InvalidResponse => f.write_str("Invalid Cloud activation response"),
        }
    }
}

impl std::error::Error for ActivationError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefreshError {
    InvalidToken,
    TokenExpired,
    DeviceRevoked,
    RateLimited {
        retry_after: Duration,
    },
    /// Cloud may have consumed the refresh token. The caller must not reuse it.
    Uncertain,
}

impl fmt::Display for RefreshError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidToken => f.write_str("Cloud rejected the refresh token"),
            Self::TokenExpired => f.write_str("Cloud refresh token has expired"),
            Self::DeviceRevoked => f.write_str("Cloud revoked this device"),
            Self::RateLimited { retry_after } => write!(
                f,
                "Cloud refresh is rate limited for {} seconds",
                retry_after.as_secs()
            ),
            Self::Uncertain => f.write_str("Cloud refresh outcome is uncertain"),
        }
    }
}

impl std::error::Error for RefreshError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceAccessError {
    InvalidToken,
    TokenExpired,
    DeviceRevoked,
}

impl fmt::Display for DeviceAccessError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidToken => f.write_str("Cloud rejected the access token"),
            Self::TokenExpired => f.write_str("Cloud access token has expired"),
            Self::DeviceRevoked => f.write_str("Cloud revoked this device"),
        }
    }
}

impl std::error::Error for DeviceAccessError {}

#[derive(Clone)]
pub struct DeviceActivationClient {
    endpoint: Url,
    http: Client,
}

impl fmt::Debug for DeviceActivationClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DeviceActivationClient")
            .finish_non_exhaustive()
    }
}

impl DeviceActivationClient {
    pub fn cloud_origin(&self) -> String {
        self.endpoint.origin().ascii_serialization()
    }

    pub fn new(cloud_origin: &str) -> Result<Self, ActivationError> {
        let origin = https_origin(cloud_origin).ok_or(ActivationError::InvalidCloudOrigin)?;
        Self::for_origin(origin)
    }

    fn for_origin(mut origin: Url) -> Result<Self, ActivationError> {
        origin.set_path(ACTIVATION_PATH);
        let http = Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .retry(reqwest::retry::never())
            .connect_timeout(Duration::from_secs(5))
            .timeout(Duration::from_secs(15))
            .build()
            .map_err(transport_error)?;
        Ok(Self {
            endpoint: origin,
            http,
        })
    }

    /// Send a one-time activation code. A lost response may mean Cloud already redeemed it.
    pub async fn activate(
        &self,
        code: &str,
        device_name: &str,
        studio_version: &str,
    ) -> Result<DeviceCredentials, ActivationError> {
        let request = ActivationRequest::new(code, device_name, studio_version)?;
        let response = self.post_json(self.endpoint.clone(), &request).await?;
        decode_response(response).await
    }

    /// A refresh consumes a single-use token. The caller owns serialization and durable replacement.
    pub async fn refresh(
        &self,
        current: &DeviceCredentials,
    ) -> Result<DeviceCredentials, RefreshError> {
        let mut endpoint = self.endpoint.clone();
        endpoint.set_path(REFRESH_PATH);
        let response = self
            .post_json(
                endpoint,
                &RefreshRequest {
                    schema_version: 1,
                    device_id: current.device_id(),
                    refresh_token: current.expose_refresh_token(),
                },
            )
            .await
            .map_err(|_| RefreshError::Uncertain)?;
        let status = response.status();
        if !matches!(
            status,
            StatusCode::OK | StatusCode::UNAUTHORIZED | StatusCode::TOO_MANY_REQUESTS
        ) {
            return Err(RefreshError::Uncertain);
        }
        let body = read_json_body(response)
            .await
            .map_err(|_| RefreshError::Uncertain)?;
        if status == StatusCode::OK {
            let next = DeviceCredentials::parse(&body).map_err(|_| RefreshError::Uncertain)?;
            if next.device_id() != current.device_id()
                || next.expose_refresh_token() == current.expose_refresh_token()
                || next.expose_access_token() == current.expose_access_token()
            {
                return Err(RefreshError::Uncertain);
            }
            return Ok(next);
        }
        let detail = parse_cloud_error(&body).map_err(|_| RefreshError::Uncertain)?;
        if let Some(retry_after) = detail.rate_limit(status) {
            return Err(RefreshError::RateLimited { retry_after });
        }
        Err(match detail.device_rejection(status) {
            Some(DeviceAccessError::InvalidToken) => RefreshError::InvalidToken,
            Some(DeviceAccessError::TokenExpired) => RefreshError::TokenExpired,
            Some(DeviceAccessError::DeviceRevoked) => RefreshError::DeviceRevoked,
            None => RefreshError::Uncertain,
        })
    }

    async fn post_json(
        &self,
        endpoint: Url,
        request: &impl Serialize,
    ) -> Result<reqwest::Response, ActivationError> {
        let body = serde_json::to_vec(request).map_err(|_| ActivationError::Transport)?;
        self.http
            .post(endpoint)
            .header(header::CONTENT_TYPE, "application/json")
            .header(header::ACCEPT, "application/json")
            .body(body)
            .send()
            .await
            .map_err(transport_error)
    }
}

#[derive(Serialize)]
struct RefreshRequest<'a> {
    schema_version: u8,
    device_id: &'a str,
    refresh_token: &'a str,
}

pub(crate) fn https_origin(value: &str) -> Option<Url> {
    let origin = Url::parse(value).ok()?;
    let is_origin = origin.scheme() == "https"
        && origin.host().is_some()
        && origin.username().is_empty()
        && origin.password().is_none()
        && origin.path() == "/"
        && origin.query().is_none()
        && origin.fragment().is_none();
    is_origin.then_some(origin)
}

#[derive(Serialize)]
struct ActivationRequest<'a> {
    schema_version: u8,
    activation_code: &'a str,
    device_name: &'a str,
    studio_version: &'a str,
    os_platform: &'static str,
}

impl<'a> ActivationRequest<'a> {
    fn new(code: &'a str, name: &'a str, version: &'a str) -> Result<Self, ActivationError> {
        let code = code.trim();
        if code.len() != 9
            || code.as_bytes().get(4) != Some(&b'-')
            || !code.bytes().enumerate().all(|(index, byte)| {
                index == 4 || matches!(byte, b'A'..=b'H' | b'J'..=b'N' | b'P'..=b'Z' | b'2'..=b'9')
            })
        {
            return Err(ActivationError::InvalidCode);
        }
        let name = name.trim();
        if !(1..=100).contains(&name.chars().count()) {
            return Err(ActivationError::InvalidDeviceName);
        }
        let parts = version.split('.');
        if parts.clone().count() != 3
            || !parts.into_iter().all(|part| {
                (1..=9).contains(&part.len())
                    && part.bytes().all(|byte| byte.is_ascii_digit())
                    && (part == "0" || !part.starts_with('0'))
            })
        {
            return Err(ActivationError::InvalidStudioVersion);
        }
        Ok(Self {
            schema_version: 1,
            activation_code: code,
            device_name: name,
            studio_version: version,
            os_platform: "windows",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeviceScope {
    #[serde(rename = "studio.sync.read")]
    SyncRead,
    #[serde(rename = "studio.package.download")]
    PackageDownload,
    #[serde(rename = "studio.summary.write")]
    SummaryWrite,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct TokenResponse {
    schema_version: u8,
    device_id: String,
    token_type: String,
    access_token: String,
    access_token_expires_in_s: u32,
    refresh_token: String,
    refresh_token_expires_at: UtcTimestamp,
    scopes: Vec<DeviceScope>,
}

/// Validated Cloud credentials for trusted native callers. Debug omits every response value.
pub struct DeviceCredentials(TokenResponse);

impl fmt::Debug for DeviceCredentials {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DeviceCredentials").finish_non_exhaustive()
    }
}

impl DeviceCredentials {
    /// Bytes for a native credential vault. This buffer contains secrets.
    pub fn to_vault_bytes(&self) -> Result<Vec<u8>, ActivationError> {
        serde_json::to_vec(&self.0).map_err(|_| ActivationError::InvalidResponse)
    }

    /// Revalidate a bundle read from the native credential vault.
    pub fn from_vault_bytes(bytes: &[u8]) -> Result<Self, ActivationError> {
        Self::parse(bytes)
    }

    fn parse(body: &[u8]) -> Result<Self, ActivationError> {
        if body.len() > MAX_RESPONSE_BYTES {
            return Err(ActivationError::InvalidResponse);
        }
        let tokens: TokenResponse =
            serde_json::from_slice(body).map_err(|_| ActivationError::InvalidResponse)?;
        if tokens.schema_version != 1
            || tokens.token_type != "Bearer"
            || !(1..=256).contains(&tokens.device_id.chars().count())
            || !(60..=86_400).contains(&tokens.access_token_expires_in_s)
            || !valid_bearer(&tokens.access_token)
            || !valid_bearer(&tokens.refresh_token)
            || tokens.scopes.is_empty()
            || tokens.scopes.len() > 3
            || tokens
                .scopes
                .iter()
                .enumerate()
                .any(|(index, scope)| tokens.scopes[..index].contains(scope))
        {
            return Err(ActivationError::InvalidResponse);
        }
        Ok(Self(tokens))
    }

    pub fn device_id(&self) -> &str {
        &self.0.device_id
    }
    pub fn expose_access_token(&self) -> &str {
        &self.0.access_token
    }
    pub fn expose_refresh_token(&self) -> &str {
        &self.0.refresh_token
    }
    pub fn access_token_lifetime(&self) -> Duration {
        Duration::from_secs(u64::from(self.0.access_token_expires_in_s))
    }
    pub fn refresh_token_expires_at(&self) -> &str {
        self.0.refresh_token_expires_at.as_str()
    }
    pub fn scopes(&self) -> &[DeviceScope] {
        &self.0.scopes
    }
}

fn valid_bearer(token: &str) -> bool {
    (32..=4096).contains(&token.len())
        && token
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"._~+/=-".contains(&byte))
}

fn transport_error(error: reqwest::Error) -> ActivationError {
    // Library errors may retain a URL or response context. Only expose a fixed category.
    if error.is_timeout() {
        ActivationError::TimedOut
    } else {
        ActivationError::Transport
    }
}

#[derive(Deserialize)]
struct CloudErrorEnvelope {
    schema_version: u8,
    request_id: String,
    error: CloudErrorDetail,
}

#[derive(Deserialize)]
struct CloudErrorDetail {
    code: String,
    category: String,
    is_retryable: bool,
    retry_after_s: Option<u16>,
}

impl CloudErrorDetail {
    fn device_rejection(&self, status: StatusCode) -> Option<DeviceAccessError> {
        if status != StatusCode::UNAUTHORIZED
            || self.category != "unauthorized"
            || self.is_retryable
            || self.retry_after_s.is_some()
        {
            return None;
        }
        match self.code.as_str() {
            "invalid_token" => Some(DeviceAccessError::InvalidToken),
            "token_expired" => Some(DeviceAccessError::TokenExpired),
            "device_revoked" => Some(DeviceAccessError::DeviceRevoked),
            _ => None,
        }
    }

    fn rate_limit(&self, status: StatusCode) -> Option<Duration> {
        match (
            status,
            self.code.as_str(),
            self.category.as_str(),
            self.is_retryable,
            self.retry_after_s,
        ) {
            (
                StatusCode::TOO_MANY_REQUESTS,
                "rate_limited",
                "unavailable",
                true,
                Some(seconds @ 1..=3600),
            ) => Some(Duration::from_secs(u64::from(seconds))),
            _ => None,
        }
    }
}

pub(crate) async fn read_device_access_error(
    response: reqwest::Response,
) -> Result<DeviceAccessError, ActivationError> {
    let status = response.status();
    let body = read_json_body(response).await?;
    parse_cloud_error(&body)?
        .device_rejection(status)
        .ok_or(ActivationError::InvalidResponse)
}

async fn decode_response(
    response: reqwest::Response,
) -> Result<DeviceCredentials, ActivationError> {
    let status = response.status();
    if status.is_server_error() {
        return Err(ActivationError::CloudUnavailable {
            status: status.as_u16(),
        });
    }
    if !matches!(
        status,
        StatusCode::CREATED
            | StatusCode::UNAUTHORIZED
            | StatusCode::CONFLICT
            | StatusCode::TOO_MANY_REQUESTS
    ) {
        return Err(ActivationError::UnexpectedStatus {
            status: status.as_u16(),
        });
    }
    let body = read_json_body(response).await?;
    if status == StatusCode::CREATED {
        return DeviceCredentials::parse(&body);
    }
    let detail = parse_cloud_error(&body)?;
    if let Some(retry_after) = detail.rate_limit(status) {
        return Err(ActivationError::RateLimited { retry_after });
    }
    Err(
        match (
            status,
            detail.code.as_str(),
            detail.category.as_str(),
            detail.is_retryable,
            detail.retry_after_s,
        ) {
            (StatusCode::UNAUTHORIZED, "activation_code_invalid", "unauthorized", false, None) => {
                ActivationError::CodeRejected
            }
            (StatusCode::CONFLICT, "studio_version_unsupported", "conflict", false, None) => {
                ActivationError::UnsupportedStudio
            }
            _ => ActivationError::InvalidResponse,
        },
    )
}

async fn read_json_body(mut response: reqwest::Response) -> Result<Vec<u8>, ActivationError> {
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
        return Err(ActivationError::InvalidResponse);
    }
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(transport_error)? {
        if chunk.len() > MAX_RESPONSE_BYTES - body.len() {
            return Err(ActivationError::InvalidResponse);
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

fn parse_cloud_error(body: &[u8]) -> Result<CloudErrorDetail, ActivationError> {
    let envelope: CloudErrorEnvelope =
        serde_json::from_slice(body).map_err(|_| ActivationError::InvalidResponse)?;
    if envelope.schema_version != 1 || !(1..=256).contains(&envelope.request_id.chars().count()) {
        return Err(ActivationError::InvalidResponse);
    }
    Ok(envelope.error)
}

#[cfg(test)]
mod tests;
