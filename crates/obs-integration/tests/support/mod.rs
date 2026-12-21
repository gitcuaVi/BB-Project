//! Mock OBS WebSocket v5 server dùng cho test: xác thực thật, event xen kẽ và lỗi có chủ đích.
use base64::{Engine, engine::general_purpose::STANDARD};
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use tokio::net::TcpListener;
use tokio::task::JoinHandle;
use tokio_tungstenite::accept_async;
use tokio_tungstenite::tungstenite::Message;

pub type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

const SALT: &str = "mock-salt";
const CHALLENGE: &str = "mock-challenge";

#[derive(Debug, Default)]
pub struct ObsState {
    pub scene: String,
    pub volumes: HashMap<String, f64>,
    /// (scene, source) -> (item id, enabled)
    pub items: HashMap<(String, String), (u64, bool)>,
    pub requests: Vec<String>,
    /// Từ chối `SetInputVolume` với mã này khi có giá trị.
    pub reject_set_volume: Option<u16>,
    /// Không bao giờ trả lời `GetInputVolume` (giả lập OBS treo).
    pub hang_on_get_volume: bool,
}

pub struct MockObs {
    pub port: u16,
    pub state: Arc<Mutex<ObsState>>,
    task: JoinHandle<()>,
}

impl Drop for MockObs {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl MockObs {
    pub fn state(&self) -> MutexGuard<'_, ObsState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

pub async fn start(password: Option<&str>) -> TestResult<MockObs> {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let port = listener.local_addr()?.port();
    let state = Arc::new(Mutex::new(ObsState {
        scene: "Live Quiz".into(),
        ..ObsState::default()
    }));
    let password = password.map(str::to_owned);
    let shared = state.clone();
    let task = tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            let state = shared.clone();
            let password = password.clone();
            tokio::spawn(async move {
                let _ = serve(stream, state, password).await;
            });
        }
    });
    Ok(MockObs { port, state, task })
}

fn expected_authentication(password: &str) -> String {
    let secret = STANDARD.encode(Sha256::digest(format!("{password}{SALT}").as_bytes()));
    STANDARD.encode(Sha256::digest(format!("{secret}{CHALLENGE}").as_bytes()))
}

async fn serve(
    stream: tokio::net::TcpStream,
    state: Arc<Mutex<ObsState>>,
    password: Option<String>,
) -> TestResult {
    let mut socket = accept_async(stream).await?;
    let mut hello = json!({ "obsWebSocketVersion": "5.5.0", "rpcVersion": 1 });
    if password.is_some() {
        hello["authentication"] = json!({ "challenge": CHALLENGE, "salt": SALT });
    }
    socket
        .send(Message::text(json!({ "op": 0, "d": hello }).to_string()))
        .await?;
    let Some(Ok(Message::Text(identify))) = socket.next().await else {
        return Ok(());
    };
    let identify: Value = serde_json::from_str(identify.as_str())?;
    if let Some(password) = &password {
        let supplied = identify["d"]["authentication"].as_str();
        if supplied != Some(expected_authentication(password).as_str()) {
            socket
                .close(Some(tokio_tungstenite::tungstenite::protocol::CloseFrame {
                    code: 4009.into(),
                    reason: "Authentication failed.".into(),
                }))
                .await?;
            return Ok(());
        }
    }
    socket
        .send(Message::text(
            json!({ "op": 2, "d": { "negotiatedRpcVersion": 1 } }).to_string(),
        ))
        .await?;
    while let Some(Ok(message)) = socket.next().await {
        let Message::Text(text) = message else {
            continue;
        };
        let request: Value = serde_json::from_str(text.as_str())?;
        let body = &request["d"];
        let kind = body["requestType"].as_str().unwrap_or_default().to_owned();
        let id = body["requestId"].clone();
        // Event xen kẽ để client chứng minh nó bỏ qua event.
        socket
            .send(Message::text(
                json!({ "op": 5, "d": { "eventType": "CurrentProgramSceneChanged" } }).to_string(),
            ))
            .await?;
        let Some(reply) = answer(&state, &kind, &body["requestData"]) else {
            continue; // Không trả lời: giả lập treo.
        };
        let (result, code, data) = reply;
        let mut status = json!({ "result": result, "code": code });
        if !result {
            status["comment"] = "mock".into();
        }
        socket
            .send(Message::text(
                json!({ "op": 7, "d": {
                    "requestType": kind, "requestId": id,
                    "requestStatus": status, "responseData": data,
                } })
                .to_string(),
            ))
            .await?;
    }
    Ok(())
}

fn answer(state: &Mutex<ObsState>, kind: &str, data: &Value) -> Option<(bool, u16, Value)> {
    let mut state = state.lock().unwrap_or_else(PoisonError::into_inner);
    state.requests.push(kind.to_owned());
    let text = |field: &str| data[field].as_str().unwrap_or_default().to_owned();
    Some(match kind {
        "GetVersion" => (
            true,
            100,
            json!({ "obsVersion": "31.0.0", "obsWebSocketVersion": "5.5.0" }),
        ),
        "GetCurrentProgramScene" => (true, 100, json!({ "currentProgramSceneName": state.scene })),
        "SetCurrentProgramScene" => {
            state.scene = text("sceneName");
            (true, 100, Value::Null)
        }
        "GetSceneItemId" => match state.items.get(&(text("sceneName"), text("sourceName"))) {
            Some((id, _)) => (true, 100, json!({ "sceneItemId": id })),
            None => (false, 600, Value::Null),
        },
        "SetSceneItemEnabled" => {
            let id = data["sceneItemId"].as_u64().unwrap_or_default();
            let enabled = data["sceneItemEnabled"].as_bool().unwrap_or_default();
            for (item_id, item_enabled) in state.items.values_mut() {
                if *item_id == id {
                    *item_enabled = enabled;
                }
            }
            (true, 100, Value::Null)
        }
        "GetInputVolume" => {
            if state.hang_on_get_volume {
                return None;
            }
            match state.volumes.get(&text("inputName")) {
                Some(db) => (
                    true,
                    100,
                    json!({ "inputVolumeDb": db, "inputVolumeMul": 1.0 }),
                ),
                None => (false, 600, Value::Null),
            }
        }
        "SetInputVolume" => {
            if let Some(code) = state.reject_set_volume {
                return Some((false, code, Value::Null));
            }
            let name = text("inputName");
            if !state.volumes.contains_key(&name) {
                return Some((false, 600, Value::Null));
            }
            let db = data["inputVolumeDb"].as_f64().unwrap_or_default();
            state.volumes.insert(name, db);
            (true, 100, Value::Null)
        }
        _ => (false, 204, Value::Null),
    })
}
