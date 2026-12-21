//! Transport HTTP thật cho live chat (09.03, ADR 0056): polling `liveChatMessages.list`.
//!
//! Chỉ làm việc gọi API và đổi lỗi HTTP thành `TransportError`. Mapping tin nhắn và resume nằm ở
//! `YouTubeConnector`. Access token do `AccessTokenSource` cấp (Studio refresh khi hết hạn); token
//! đi trong header, không đi trong URL, và không xuất hiện trong lỗi hay `Debug`.

#[cfg(test)]
mod tests;

use crate::oauth::AccessToken;
use crate::{ChatTransport, TransportError};
use reqwest::{Client, StatusCode, Url, header};
use serde::Deserialize;
use serde_json::Value;
use std::fmt;
use std::future::Future;
use std::time::Duration;

const MESSAGES_ENDPOINT: &str = "https://www.googleapis.com/youtube/v3/liveChat/messages";
const PARTS: &str = "snippet,authorDetails";
/// Kích thước ảnh đại diện mặc định của YouTube; Overlay thu nhỏ lại.
const PROFILE_IMAGE_SIZE: &str = "88";
/// Một trang tối đa 500 tin; mỗi tin vài trăm byte tới vài KiB.
const MAX_RESPONSE_BYTES: usize = 4 * 1024 * 1024;
const MAX_RETRY_AFTER_MS: u64 = 60 * 60 * 1000;

/// Nguồn access token còn hạn. Studio implement bằng refresh token trong credential vault.
pub trait AccessTokenSource: Send + Sync {
    fn access_token(&self) -> impl Future<Output = Result<AccessToken, TransportError>> + Send;

    /// Gọi sau khi YouTube trả 401: lần `access_token` kế tiếp phải lấy token mới.
    fn invalidate(&self);
}

#[derive(Deserialize)]
struct ErrorEnvelope {
    error: ErrorBody,
}

#[derive(Deserialize)]
struct ErrorBody {
    #[serde(default)]
    errors: Vec<ErrorItem>,
}

#[derive(Deserialize)]
struct ErrorItem {
    reason: Option<String>,
}

pub struct HttpChatTransport<A> {
    endpoint: Url,
    http: Client,
    tokens: A,
}

impl<A> fmt::Debug for HttpChatTransport<A> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("HttpChatTransport")
            .finish_non_exhaustive()
    }
}

impl<A: AccessTokenSource> HttpChatTransport<A> {
    pub fn google(tokens: A) -> Result<Self, TransportError> {
        let endpoint = Url::parse(MESSAGES_ENDPOINT).map_err(|_| network_failure())?;
        Self::build(endpoint, true, tokens)
    }

    /// `https_only = false` chỉ dùng cho server giả lập trên loopback trong test.
    pub(crate) fn build(
        endpoint: Url,
        https_only: bool,
        tokens: A,
    ) -> Result<Self, TransportError> {
        let http = Client::builder()
            .https_only(https_only)
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .retry(reqwest::retry::never())
            .connect_timeout(Duration::from_secs(5))
            .timeout(Duration::from_secs(20))
            .build()
            .map_err(|_| network_failure())?;
        Ok(Self {
            endpoint,
            http,
            tokens,
        })
    }

    /// Một lần gọi, thử lại đúng một lần với token mới nếu YouTube trả 401.
    async fn fetch_page(
        &self,
        live_chat_id: &str,
        page_token: Option<&str>,
    ) -> Result<Value, TransportError> {
        let token = self.tokens.access_token().await?;
        match self.request(live_chat_id, page_token, &token).await {
            Err(error) if error.status == Some(401) => {
                self.tokens.invalidate();
                let fresh = self.tokens.access_token().await?;
                self.request(live_chat_id, page_token, &fresh).await
            }
            other => other,
        }
    }

    async fn request(
        &self,
        live_chat_id: &str,
        page_token: Option<&str>,
        token: &AccessToken,
    ) -> Result<Value, TransportError> {
        let mut url = self.endpoint.clone();
        {
            let mut query = url.query_pairs_mut();
            query
                .append_pair("liveChatId", live_chat_id)
                .append_pair("part", PARTS)
                .append_pair("profileImageSize", PROFILE_IMAGE_SIZE);
            if let Some(page_token) = page_token {
                query.append_pair("pageToken", page_token);
            }
        }
        let response = self
            .http
            .get(url)
            .bearer_auth(token.expose())
            .header(header::ACCEPT, "application/json")
            .send()
            .await
            .map_err(|_| network_failure())?;
        let status = response.status();
        let retry_after_ms = retry_after_ms(response.headers());
        let body = read_body(response, status).await?;
        if status == StatusCode::OK {
            return serde_json::from_slice(&body).map_err(|_| TransportError {
                status: Some(status.as_u16()),
                reason: Some("invalidResponse".to_owned()),
                retry_after_ms: None,
            });
        }
        Err(TransportError {
            status: Some(status.as_u16()),
            reason: error_reason(&body),
            retry_after_ms,
        })
    }
}

impl<A: AccessTokenSource> ChatTransport for HttpChatTransport<A> {
    fn fetch(
        &mut self,
        live_chat_id: &str,
        page_token: Option<&str>,
    ) -> impl Future<Output = Result<Value, TransportError>> + Send {
        self.fetch_page(live_chat_id, page_token)
    }
}

/// Lỗi mạng, DNS, TLS hoặc timeout. Không mang URL hay chi tiết của `reqwest::Error`.
fn network_failure() -> TransportError {
    TransportError {
        status: None,
        reason: None,
        retry_after_ms: None,
    }
}

fn error_reason(body: &[u8]) -> Option<String> {
    serde_json::from_slice::<ErrorEnvelope>(body)
        .ok()?
        .error
        .errors
        .into_iter()
        .next()?
        .reason
}

/// `Retry-After` dạng số giây; dạng ngày giờ HTTP bị bỏ qua. Kẹp ở một giờ.
fn retry_after_ms(headers: &header::HeaderMap) -> Option<u64> {
    let seconds: u64 = headers
        .get(header::RETRY_AFTER)?
        .to_str()
        .ok()?
        .trim()
        .parse()
        .ok()?;
    Some(seconds.saturating_mul(1000).min(MAX_RETRY_AFTER_MS))
}

async fn read_body(
    mut response: reqwest::Response,
    status: StatusCode,
) -> Result<Vec<u8>, TransportError> {
    let too_large = || TransportError {
        status: Some(status.as_u16()),
        reason: Some("invalidResponse".to_owned()),
        retry_after_ms: None,
    };
    if response
        .content_length()
        .is_some_and(|size| size > MAX_RESPONSE_BYTES as u64)
    {
        return Err(too_large());
    }
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| network_failure())? {
        if chunk.len() > MAX_RESPONSE_BYTES - body.len() {
            return Err(too_large());
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}
