//! Gửi event tới `POST /control/events` của Local API. Token control lấy từ biến môi trường,
//! không nhận qua argv và không bao giờ in ra.
use serde::Deserialize;
use serde_json::Value;
use std::{fmt, time::Duration};

pub const TOKEN_ENV: &str = "LQS_CONTROL_TOKEN";
const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);
/// Backpressure/503: lùi rồi gửi lại cùng event (cùng event_id nên không chấm trùng).
const MAX_RETRIES: u32 = 5;
const RETRY_DELAY: Duration = Duration::from_millis(50);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    pub status: String,
    pub code: Option<String>,
}

#[derive(Debug)]
pub enum SinkError {
    MissingToken,
    Client(reqwest::Error),
    /// 401/403/4xx: cấu hình sai, dừng thay vì gửi tiếp.
    Http(u16),
    /// Vẫn bận sau khi đã retry.
    Unavailable,
}
impl fmt::Display for SinkError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingToken => write!(f, "set {TOKEN_ENV} to the Local API control token"),
            // reqwest error có thể chứa URL nhưng không chứa token (token nằm ở header).
            Self::Client(source) => write!(f, "request failed: {source}"),
            Self::Http(status) => write!(f, "Local API returned HTTP {status}"),
            Self::Unavailable => f.write_str("Local API stayed busy after retries"),
        }
    }
}
impl std::error::Error for SinkError {}

#[derive(Deserialize)]
struct Body {
    status: String,
    #[serde(default)]
    code: Option<String>,
}

pub struct HttpSink {
    client: reqwest::Client,
    endpoint: String,
    token: String,
}
impl fmt::Debug for HttpSink {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HttpSink")
            .field("endpoint", &self.endpoint)
            .finish_non_exhaustive()
    }
}

impl HttpSink {
    /// `base_url` ví dụ `http://127.0.0.1:21337` (lấy từ discovery file của Local API).
    pub fn new(base_url: &str, token: String) -> Result<Self, SinkError> {
        if token.is_empty() {
            return Err(SinkError::MissingToken);
        }
        let client = reqwest::Client::builder()
            .timeout(REQUEST_TIMEOUT)
            .no_proxy()
            .build()
            .map_err(SinkError::Client)?;
        Ok(Self {
            client,
            endpoint: format!("{}/control/events", base_url.trim_end_matches('/')),
            token,
        })
    }

    pub fn from_env(base_url: &str) -> Result<Self, SinkError> {
        let token = std::env::var(TOKEN_ENV).map_err(|_| SinkError::MissingToken)?;
        Self::new(base_url, token)
    }

    pub async fn send(&self, event: &Value) -> Result<Outcome, SinkError> {
        let body = serde_json::to_vec(event).unwrap_or_default();
        for attempt in 0..=MAX_RETRIES {
            let response = self
                .client
                .post(&self.endpoint)
                .bearer_auth(&self.token)
                .header("content-type", "application/json")
                .body(body.clone())
                .send()
                .await
                .map_err(SinkError::Client)?;
            let status = response.status();
            if status.as_u16() == 503 {
                tokio::time::sleep(RETRY_DELAY * (attempt + 1)).await;
                continue;
            }
            if !status.is_success() {
                return Err(SinkError::Http(status.as_u16()));
            }
            let bytes = response.bytes().await.map_err(SinkError::Client)?;
            let parsed: Body = serde_json::from_slice(&bytes).map_err(|_| SinkError::Http(200))?;
            if parsed.status == "backpressure" && attempt < MAX_RETRIES {
                tokio::time::sleep(RETRY_DELAY * (attempt + 1)).await;
                continue;
            }
            return Ok(Outcome {
                status: parsed.status,
                code: parsed.code,
            });
        }
        Err(SinkError::Unavailable)
    }
}
