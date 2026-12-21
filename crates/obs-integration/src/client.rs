//! 11.02 — Client OBS WebSocket v5.
//!
//! Chỉ nhận endpoint loopback. API cố ý không có start/stop stream hay recording: người vận hành
//! tự bắt đầu phát sóng trong OBS. Mỗi request chờ phản hồi cùng `requestId`, bỏ qua event.
use crate::auth::{ObsPassword, authentication_string};
use crate::error::ObsError;
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use std::net::IpAddr;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use tokio::net::TcpStream;
use tokio::sync::Mutex;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::protocol::WebSocketConfig;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async_with_config};

const RPC_VERSION: u64 = 1;
const MAX_MESSAGE_BYTES: usize = 1024 * 1024;
const AUTHENTICATION_FAILED_CLOSE_CODE: u16 = 4009;
/// Giới hạn dB hợp lệ của `inputVolumeDb` trong OBS.
pub const MIN_VOLUME_DB: f64 = -100.0;
pub const MAX_VOLUME_DB: f64 = 26.0;

/// Địa chỉ OBS WebSocket. Chỉ loopback, để mật khẩu và điều khiển không đi qua mạng.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObsEndpoint {
    host: String,
    port: u16,
}

impl ObsEndpoint {
    pub fn loopback(port: u16) -> Self {
        Self {
            host: "127.0.0.1".to_owned(),
            port,
        }
    }

    pub fn new(host: &str, port: u16) -> Result<Self, ObsError> {
        // Only literal loopback addresses: a name would need resolving, and a hosts file or DNS
        // answer could point it elsewhere.
        let is_loopback = host.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback());
        if !is_loopback || port == 0 {
            return Err(ObsError::InvalidConfiguration);
        }
        Ok(Self {
            host: if host.contains(':') {
                format!("[{host}]")
            } else {
                host.to_owned()
            },
            port,
        })
    }

    fn url(&self) -> String {
        format!("ws://{}:{}", self.host, self.port)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObsVersion {
    pub obs: String,
    pub websocket: String,
}

type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

pub struct ObsClient {
    socket: Mutex<Socket>,
    request_timeout: Duration,
    next_request: AtomicU64,
}

impl std::fmt::Debug for ObsClient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ObsClient").finish_non_exhaustive()
    }
}

impl ObsClient {
    /// Kết nối và xác thực. `timeout` áp cho cả bắt tay và từng request sau đó.
    pub async fn connect(
        endpoint: &ObsEndpoint,
        password: Option<&ObsPassword>,
        timeout: Duration,
    ) -> Result<Self, ObsError> {
        if timeout.is_zero() {
            return Err(ObsError::InvalidConfiguration);
        }
        let socket = tokio::time::timeout(timeout, handshake(endpoint, password))
            .await
            .map_err(|_| ObsError::Timeout)??;
        Ok(Self {
            socket: Mutex::new(socket),
            request_timeout: timeout,
            next_request: AtomicU64::new(1),
        })
    }

    pub async fn version(&self) -> Result<ObsVersion, ObsError> {
        let data = self.request("GetVersion", None).await?;
        Ok(ObsVersion {
            obs: string_field(&data, "obsVersion")?,
            websocket: string_field(&data, "obsWebSocketVersion")?,
        })
    }

    pub async fn current_scene(&self) -> Result<String, ObsError> {
        let data = self.request("GetCurrentProgramScene", None).await?;
        string_field(&data, "currentProgramSceneName")
    }

    pub async fn set_current_scene(&self, scene: &str) -> Result<(), ObsError> {
        check_name(scene)?;
        self.request(
            "SetCurrentProgramScene",
            Some(json!({ "sceneName": scene })),
        )
        .await
        .map(|_| ())
    }

    /// Bật hoặc tắt một nguồn (ví dụ Browser Source overlay) trong một scene.
    pub async fn set_source_visible(
        &self,
        scene: &str,
        source: &str,
        visible: bool,
    ) -> Result<(), ObsError> {
        check_name(scene)?;
        check_name(source)?;
        let item = self
            .request(
                "GetSceneItemId",
                Some(json!({ "sceneName": scene, "sourceName": source })),
            )
            .await?;
        let item_id = item
            .get("sceneItemId")
            .and_then(Value::as_u64)
            .ok_or(ObsError::Protocol)?;
        self.request(
            "SetSceneItemEnabled",
            Some(json!({
                "sceneName": scene,
                "sceneItemId": item_id,
                "sceneItemEnabled": visible,
            })),
        )
        .await
        .map(|_| ())
    }

    pub async fn input_volume_db(&self, input: &str) -> Result<f64, ObsError> {
        check_name(input)?;
        let data = self
            .request("GetInputVolume", Some(json!({ "inputName": input })))
            .await?;
        let db = data
            .get("inputVolumeDb")
            .and_then(Value::as_f64)
            .ok_or(ObsError::Protocol)?;
        // OBS dùng -inf cho im lặng; giới hạn về sàn để giá trị luôn lưu và khôi phục được.
        Ok(db.clamp(MIN_VOLUME_DB, MAX_VOLUME_DB))
    }

    pub async fn set_input_volume_db(&self, input: &str, db: f64) -> Result<(), ObsError> {
        check_name(input)?;
        if !db.is_finite() || !(MIN_VOLUME_DB..=MAX_VOLUME_DB).contains(&db) {
            return Err(ObsError::InvalidConfiguration);
        }
        self.request(
            "SetInputVolume",
            Some(json!({ "inputName": input, "inputVolumeDb": db })),
        )
        .await
        .map(|_| ())
    }

    async fn request(&self, kind: &str, data: Option<Value>) -> Result<Value, ObsError> {
        let id = format!("lqs-{}", self.next_request.fetch_add(1, Ordering::Relaxed));
        let mut message = json!({ "requestType": kind, "requestId": id });
        if let Some(data) = data {
            message["requestData"] = data;
        }
        let envelope = json!({ "op": 6, "d": message });
        let mut socket = self.socket.lock().await;
        tokio::time::timeout(self.request_timeout, async {
            send(&mut socket, &envelope).await?;
            loop {
                let reply = receive(&mut socket).await?;
                if reply.get("op").and_then(Value::as_u64) != Some(7) {
                    continue; // Event hoặc op khác: không thuộc request này.
                }
                let body = reply.get("d").ok_or(ObsError::Protocol)?;
                if body.get("requestId").and_then(Value::as_str) != Some(id.as_str()) {
                    continue; // Phản hồi muộn của request đã hết hạn.
                }
                return response_data(body);
            }
        })
        .await
        .map_err(|_| ObsError::Timeout)?
    }
}

fn response_data(body: &Value) -> Result<Value, ObsError> {
    let status = body.get("requestStatus").ok_or(ObsError::Protocol)?;
    if status.get("result").and_then(Value::as_bool) == Some(true) {
        return Ok(body.get("responseData").cloned().unwrap_or(Value::Null));
    }
    let code = status
        .get("code")
        .and_then(Value::as_u64)
        .and_then(|code| u16::try_from(code).ok())
        .ok_or(ObsError::Protocol)?;
    Err(ObsError::Rejected { code })
}

fn check_name(name: &str) -> Result<(), ObsError> {
    if name.is_empty() || name.len() > 256 || name.chars().any(char::is_control) {
        return Err(ObsError::InvalidConfiguration);
    }
    Ok(())
}

fn string_field(data: &Value, field: &str) -> Result<String, ObsError> {
    data.get(field)
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or(ObsError::Protocol)
}

async fn handshake(
    endpoint: &ObsEndpoint,
    password: Option<&ObsPassword>,
) -> Result<Socket, ObsError> {
    let config = WebSocketConfig::default()
        .max_message_size(Some(MAX_MESSAGE_BYTES))
        .max_frame_size(Some(MAX_MESSAGE_BYTES));
    let (mut socket, _) = connect_async_with_config(endpoint.url(), Some(config), false)
        .await
        .map_err(|_| ObsError::Unreachable)?;
    let hello = receive(&mut socket).await?;
    if hello.get("op").and_then(Value::as_u64) != Some(0) {
        return Err(ObsError::Protocol);
    }
    let hello = hello.get("d").ok_or(ObsError::Protocol)?;
    let mut identify = json!({ "rpcVersion": RPC_VERSION, "eventSubscriptions": 0 });
    if let Some(challenge) = hello.get("authentication") {
        let password = password.ok_or(ObsError::AuthRequired)?;
        let salt = string_field(challenge, "salt")?;
        let challenge = string_field(challenge, "challenge")?;
        identify["authentication"] =
            Value::String(authentication_string(password, &salt, &challenge));
    }
    send(&mut socket, &json!({ "op": 1, "d": identify })).await?;
    let identified = receive(&mut socket).await?;
    if identified.get("op").and_then(Value::as_u64) != Some(2) {
        return Err(ObsError::Protocol);
    }
    Ok(socket)
}

async fn send(socket: &mut Socket, value: &Value) -> Result<(), ObsError> {
    socket
        .send(Message::text(value.to_string()))
        .await
        .map_err(|_| ObsError::Closed)
}

async fn receive(socket: &mut Socket) -> Result<Value, ObsError> {
    loop {
        match socket.next().await {
            Some(Ok(Message::Text(text))) => {
                return serde_json::from_str(text.as_str()).map_err(|_| ObsError::Protocol);
            }
            Some(Ok(Message::Close(frame))) => {
                let code = frame.map(|frame| u16::from(frame.code));
                return Err(if code == Some(AUTHENTICATION_FAILED_CLOSE_CODE) {
                    ObsError::AuthFailed
                } else {
                    ObsError::Closed
                });
            }
            Some(Ok(Message::Ping(_) | Message::Pong(_))) => {}
            Some(Ok(_)) => return Err(ObsError::Protocol),
            Some(Err(_)) | None => return Err(ObsError::Closed),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_loopback_endpoints_are_accepted() {
        for host in ["127.0.0.1", "::1", "127.0.0.2"] {
            assert!(ObsEndpoint::new(host, 4455).is_ok(), "{host}");
        }
        for host in [
            "192.168.1.10",
            "obs.example.com",
            "0.0.0.0",
            "",
            "127.0.0.1:80",
        ] {
            assert_eq!(
                ObsEndpoint::new(host, 4455),
                Err(ObsError::InvalidConfiguration),
                "{host}"
            );
        }
        assert!(ObsEndpoint::new("127.0.0.1", 0).is_err());
        assert_eq!(
            ObsEndpoint::new("::1", 4455).map(|e| e.url()),
            Ok("ws://[::1]:4455".to_owned())
        );
    }
}
