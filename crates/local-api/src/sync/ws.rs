//! WebSocket `/ws/overlay` (overlay hoặc preview) và `/ws/control` (control).
//! Token qua `?token=` là ngoại lệ duy nhất (browser không đặt được header WebSocket, ADR 0022).
use super::{
    OverlayConnectionMonitor, StateSyncApi,
    stream::{Cursor, StateStream, StreamMessage},
};
use crate::auth::{AuthRejection, LocalRole};
use axum::{
    Router,
    extract::{
        Query, State,
        rejection::QueryRejection,
        ws::{CloseFrame, Message, WebSocket, WebSocketUpgrade, close_code},
    },
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::get,
};
use serde::Deserialize;
use std::time::Duration;
use tokio::sync::broadcast::error::RecvError;

/// Client phải gửi `hello` trong khoảng này sau khi mở socket.
pub(crate) const HELLO_TIMEOUT: Duration = Duration::from_secs(10);
/// Server gửi Ping theo chu kỳ; không nhận frame nào trong `IDLE_LIMIT` thì đóng.
pub(crate) const HEARTBEAT_INTERVAL: Duration = Duration::from_secs(15);
const IDLE_LIMIT: Duration = Duration::from_secs(45);
/// Một message không gửi xong trong thời gian này → client quá chậm, đóng để không giữ tài nguyên.
const SEND_TIMEOUT: Duration = Duration::from_secs(5);
const MAX_CLIENT_MESSAGE_BYTES: usize = 4096;

pub(crate) fn routes(api: Option<StateSyncApi>) -> Router {
    Router::new()
        .route("/ws/overlay", get(overlay))
        .route("/ws/control", get(control))
        .with_state(api)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TokenQuery {
    token: String,
}

type Upgrade = Result<WebSocketUpgrade, axum::extract::ws::rejection::WebSocketUpgradeRejection>;

async fn overlay(
    State(api): State<Option<StateSyncApi>>,
    query: Result<Query<TokenQuery>, QueryRejection>,
    upgrade: Upgrade,
) -> Response {
    accept(api, query, upgrade, LocalRole::Overlay)
}

async fn control(
    State(api): State<Option<StateSyncApi>>,
    query: Result<Query<TokenQuery>, QueryRejection>,
    upgrade: Upgrade,
) -> Response {
    accept(api, query, upgrade, LocalRole::Control)
}

fn accept(
    api: Option<StateSyncApi>,
    query: Result<Query<TokenQuery>, QueryRejection>,
    upgrade: Upgrade,
    role: LocalRole,
) -> Response {
    let Some(api) = api else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    let Ok(Query(query)) = query else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let authorization = if role == LocalRole::Overlay {
        api.auth.require_overlay_stream(&query.token)
    } else {
        api.auth.require(&query.token, role)
    };
    let principal = match authorization {
        Ok(principal) => principal,
        Err(AuthRejection::Unauthenticated) => return StatusCode::UNAUTHORIZED.into_response(),
        Err(AuthRejection::WrongRole) => return StatusCode::FORBIDDEN.into_response(),
    };
    let Ok(upgrade) = upgrade else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    let monitor = api
        .overlay_monitor
        .as_ref()
        .filter(|monitor| monitor.monitors(&principal))
        .cloned();
    upgrade
        .max_message_size(MAX_CLIENT_MESSAGE_BYTES)
        .on_upgrade(move |socket| serve(socket, api, monitor))
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum ClientMessage {
    Hello(Option<Cursor>),
    Resync,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum WireType {
    Hello,
    ResyncRequest,
}
#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum WireReason {
    SequenceGap,
    StreamChanged,
    ApplyFailed,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WireClientMessage {
    schema_version: u64,
    message_type: WireType,
    #[serde(default, deserialize_with = "crate::json::present")]
    last_stream_id: Option<String>,
    #[serde(default, deserialize_with = "crate::json::present")]
    last_applied_sequence_number: Option<u64>,
    /// Chỉ kiểm có mặt; mọi lý do resync đều được trả bằng snapshot.
    #[serde(default, deserialize_with = "crate::json::present")]
    resync_reason: Option<WireReason>,
}

const MAX_SEQUENCE: u64 = 9_007_199_254_740_991;

/// Parse `state-sync-client-message` v1 kèm ràng buộc if/then; `None` nghĩa là vi phạm protocol.
pub(crate) fn parse_client_message(text: &str) -> Option<ClientMessage> {
    let wire: WireClientMessage = serde_json::from_str(text).ok()?;
    if wire.schema_version != 1 {
        return None;
    }
    let stream_ok = wire
        .last_stream_id
        .as_ref()
        .is_none_or(|id| (1..=256).contains(&id.chars().count()));
    if !stream_ok
        || wire
            .last_applied_sequence_number
            .is_some_and(|n| n > MAX_SEQUENCE)
    {
        return None;
    }
    let cursor = match (wire.last_stream_id, wire.last_applied_sequence_number) {
        (Some(stream_id), Some(last_applied)) => Some(Cursor {
            stream_id,
            last_applied,
        }),
        (None, None) => None,
        _ => return None,
    };
    match (wire.message_type, wire.resync_reason.is_some()) {
        (WireType::Hello, false) => Some(ClientMessage::Hello(cursor)),
        (WireType::ResyncRequest, true) if cursor.is_some() => Some(ClientMessage::Resync),
        _ => None,
    }
}

async fn serve(
    mut socket: WebSocket,
    api: StateSyncApi,
    monitor: Option<OverlayConnectionMonitor>,
) {
    let shutdown = async move {
        match api.shutdown {
            Some(mut signal) => {
                let _ = signal.changed().await;
            }
            None => std::future::pending().await,
        }
    };
    tokio::select! {
        biased;
        _ = shutdown => close(&mut socket, close_code::AWAY, "server shutting down").await,
        () = sync(&mut socket, api.stream, monitor) => {}
    }
}

async fn sync(
    socket: &mut WebSocket,
    stream: StateStream,
    monitor: Option<OverlayConnectionMonitor>,
) {
    let Ok(Some(Ok(Message::Text(text)))) =
        tokio::time::timeout(HELLO_TIMEOUT, socket.recv()).await
    else {
        close(socket, close_code::POLICY, "hello required").await;
        return;
    };
    let Some(ClientMessage::Hello(cursor)) = parse_client_message(&text) else {
        close(socket, close_code::POLICY, "invalid hello").await;
        return;
    };
    let (initial, mut receiver) = stream.subscribe(cursor.as_ref());
    for message in initial {
        if !send(socket, message).await {
            return;
        }
    }
    let _presence = monitor.as_ref().map(OverlayConnectionMonitor::connected);
    let mut heartbeat = tokio::time::interval(HEARTBEAT_INTERVAL);
    heartbeat.tick().await;
    let mut last_seen = tokio::time::Instant::now();
    loop {
        tokio::select! {
            incoming = socket.recv() => {
                let text = match incoming {
                    Some(Ok(Message::Text(text))) => text,
                    Some(Ok(Message::Pong(_) | Message::Ping(_))) => {
                        last_seen = tokio::time::Instant::now();
                        continue;
                    }
                    Some(Ok(Message::Binary(_))) => {
                        close(socket, close_code::UNSUPPORTED, "text only").await;
                        return;
                    }
                    Some(Ok(Message::Close(_)) | Err(_)) | None => return,
                };
                last_seen = tokio::time::Instant::now();
                match parse_client_message(&text) {
                    // hello lặp lại hoặc resync: snapshot mới; delta cũ trong hàng đợi bị client bỏ qua.
                    Some(_) => {
                        if !send(socket, stream.current_snapshot()).await {
                            return;
                        }
                    }
                    None => {
                        close(socket, close_code::POLICY, "invalid message").await;
                        return;
                    }
                }
            }
            outgoing = receiver.recv() => {
                let message = match outgoing {
                    Ok(message) => message,
                    // Client chậm: đăng ký lại để bỏ cả backlog còn trong queue. Snapshot và queue
                    // mới lấy dưới cùng lock nên không mất delta nào sau snapshot.
                    Err(RecvError::Lagged(_)) => {
                        let (snapshot, fresh) = stream.subscribe(None);
                        receiver = fresh;
                        for message in snapshot {
                            if !send(socket, message).await {
                                return;
                            }
                        }
                        continue;
                    }
                    Err(RecvError::Closed) => return,
                };
                if !send(socket, message).await {
                    return;
                }
            }
            // Hạn tính từ frame cuối, không chờ tới nhịp Ping kế tiếp.
            () = tokio::time::sleep_until(last_seen + IDLE_LIMIT) => {
                close(socket, close_code::AWAY, "heartbeat timeout").await;
                return;
            }
            _ = heartbeat.tick() => {
                let ping = tokio::time::timeout(
                    SEND_TIMEOUT,
                    socket.send(Message::Ping(Default::default())),
                )
                .await;
                if !matches!(ping, Ok(Ok(()))) {
                    return;
                }
            }
        }
    }
}

async fn send(socket: &mut WebSocket, message: StreamMessage) -> bool {
    let sent =
        tokio::time::timeout(SEND_TIMEOUT, socket.send(Message::Text((&*message).into()))).await;
    matches!(sent, Ok(Ok(())))
}

async fn close(socket: &mut WebSocket, code: u16, reason: &'static str) {
    let frame = CloseFrame {
        code,
        reason: reason.into(),
    };
    // Socket có thể đã hỏng; không còn gì để làm nếu gửi close thất bại.
    let _ = tokio::time::timeout(SEND_TIMEOUT, socket.send(Message::Close(Some(frame)))).await;
}
