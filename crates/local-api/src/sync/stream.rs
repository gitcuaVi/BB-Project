//! Luồng state một lần chạy: sequence tăng dần, history bounded để replay, broadcast bounded.
use super::view::{GameView, derive_effects};
use crate::commands::{RuntimeClock, utc_text};
use live_quiz_connector_core::ConnectorHealth;
use live_quiz_domain::Platform;
use serde::Serialize;
use serde_json::json;
use std::{
    collections::VecDeque,
    fmt,
    sync::{Arc, Mutex, PoisonError},
};
use tokio::sync::{broadcast, watch};

/// Số delta gần nhất giữ để replay khi client reconnect với cursor còn trong buffer.
pub(crate) const HISTORY_DELTAS: usize = 256;
/// Hàng đợi gửi của mỗi client; client chậm hơn bị `Lagged` và nhận snapshot mới.
pub(crate) const CLIENT_QUEUE: usize = 256;

pub(crate) type StreamMessage = Arc<str>;

struct Inner {
    sequence: u64,
    snapshot_version: u64,
    current: GameView,
    /// Health of each platform source, one entry per platform, in platform order.
    connectors: Vec<ConnectorStatus>,
    history: VecDeque<(u64, StreamMessage)>,
}

/// Health of one platform source as the state stream reports it (`connector` in game-view).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ConnectorStatus {
    pub platform: Platform,
    pub status: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error_code: Option<String>,
}

/// Same pattern as `error_code` in the game-view schema.
fn is_stable_error_code(code: &str) -> bool {
    let mut chars = code.chars();
    chars.next().is_some_and(|first| first.is_ascii_lowercase())
        && code.len() <= 64
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

/// Cursor client gửi trong `hello`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Cursor {
    pub(crate) stream_id: String,
    pub(crate) last_applied: u64,
}

/// State stream dùng chung giữa Engine worker (publish) và WebSocket handlers (subscribe).
#[derive(Clone)]
pub struct StateStream {
    stream_id: Arc<str>,
    clock: Arc<dyn RuntimeClock>,
    inner: Arc<Mutex<Inner>>,
    sender: broadcast::Sender<StreamMessage>,
    /// `true` while the current round is announcing its result (the voice is being prepared or
    /// played). Native observers such as OBS ducking watch it; it carries no game data.
    announcing: Arc<watch::Sender<bool>>,
}
impl fmt::Debug for StateStream {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StateStream")
            .field("stream_id", &self.stream_id)
            .finish_non_exhaustive()
    }
}

impl StateStream {
    /// `stream_id` mới cho mỗi lần chạy runtime: client thấy ID khác sẽ bỏ state cũ.
    pub fn new(clock: Arc<dyn RuntimeClock>) -> Result<Self, getrandom::Error> {
        use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
        let mut entropy = [0u8; 12];
        getrandom::fill(&mut entropy)?;
        Ok(Self::with_id(
            format!("stream-{}", URL_SAFE_NO_PAD.encode(entropy)),
            clock,
        ))
    }

    pub(crate) fn with_id(stream_id: String, clock: Arc<dyn RuntimeClock>) -> Self {
        let (sender, _) = broadcast::channel(CLIENT_QUEUE);
        Self {
            stream_id: stream_id.into(),
            clock,
            inner: Arc::new(Mutex::new(Inner {
                sequence: 0,
                snapshot_version: 0,
                current: GameView::empty(),
                connectors: Vec::new(),
                history: VecDeque::new(),
            })),
            sender,
            announcing: Arc::new(watch::channel(false).0),
        }
    }

    pub fn stream_id(&self) -> &str {
        &self.stream_id
    }

    /// Follows whether a round result is being announced. Changes are published together with
    /// the round delta, so a watcher never sees a state the Overlay has not been sent.
    pub fn announcing(&self) -> watch::Receiver<bool> {
        self.announcing.subscribe()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Phát delta cho mọi entity thay đổi và effect suy ra; trả số delta đã phát.
    /// Gọi từ Engine worker (đồng bộ, không await); broadcast không block.
    pub(crate) fn publish(&self, view: GameView) -> usize {
        let mut inner = self.lock();
        let mut deltas = Vec::new();
        if inner.current.session != view.session {
            deltas.push(("session_updated", json!({"session": view.session})));
        }
        if inner.current.round != view.round {
            deltas.push(("round_updated", json!({"round": view.round})));
        }
        if inner.current.leaderboard != view.leaderboard {
            deltas.push((
                "leaderboard_updated",
                json!({"leaderboard": view.leaderboard}),
            ));
        }
        for effect in derive_effects(&inner.current, &view) {
            deltas.push(("effect_triggered", json!({"effect": effect})));
        }
        if inner.current.voice != view.voice {
            deltas.push(("voice_updated", json!({"voice": view.voice})));
        }
        let count = deltas.len();
        for (delta_type, payload) in deltas {
            self.emit(&mut inner, delta_type, payload);
        }
        let is_announcing = view
            .round
            .get("round_state")
            .and_then(|state| state.as_str())
            == Some("announcing");
        self.announcing.send_if_modified(|current| {
            let changed = *current != is_announcing;
            *current = is_announcing;
            changed
        });
        inner.current = view;
        count
    }

    /// Gán sequence, lưu history và broadcast một delta. Gọi dưới lock.
    fn emit(&self, inner: &mut Inner, delta_type: &str, payload: serde_json::Value) {
        inner.sequence += 1;
        let message: StreamMessage = json!({
            "schema_version": 1,
            "message_type": "delta",
            "stream_id": &*self.stream_id,
            "sequence_number": inner.sequence,
            "emitted_at": utc_text(self.clock.unix_millis()),
            "server_monotonic_ms": self.clock.monotonic_ms(),
            "delta_type": delta_type,
            "payload": payload,
        })
        .to_string()
        .into();
        let sequence = inner.sequence;
        inner.history.push_back((sequence, message.clone()));
        while inner.history.len() > HISTORY_DELTAS {
            inner.history.pop_front();
        }
        // Không có subscriber không phải lỗi: delta vẫn nằm trong history.
        let _ = self.sender.send(message);
    }

    /// Ghi health của một nguồn nền tảng và phát `connector_status_updated` nếu có thay đổi.
    /// Gọi từ connector in-process; trả `true` khi đã phát delta. Mã lỗi không đúng mẫu ổn định
    /// của contract bị bỏ (trạng thái vẫn được ghi) để một chuỗi tự do không đi vào Overlay.
    pub fn set_connector(
        &self,
        platform: Platform,
        health: ConnectorHealth,
        error_code: Option<&str>,
    ) -> bool {
        let status = ConnectorStatus {
            platform,
            status: health.as_str(),
            error_code: error_code
                .filter(|code| is_stable_error_code(code))
                .map(str::to_owned),
        };
        let mut inner = self.lock();
        let slot = inner
            .connectors
            .iter()
            .position(|existing| existing.platform == platform);
        match slot {
            Some(index) if inner.connectors[index] == status => return false,
            Some(index) => inner.connectors[index] = status.clone(),
            None => {
                inner.connectors.push(status.clone());
                inner.connectors.sort_by_key(|existing| existing.platform);
            }
        }
        self.emit(
            &mut inner,
            "connector_status_updated",
            json!({"connector": status}),
        );
        true
    }

    /// Health hiện tại của từng nguồn đã báo, theo thứ tự nền tảng.
    pub fn connectors(&self) -> Vec<ConnectorStatus> {
        self.lock().connectors.clone()
    }

    /// Đăng ký client. Dưới cùng lock với `publish` nên không mất hoặc nhân đôi delta giữa
    /// message khởi đầu và luồng live.
    pub(crate) fn subscribe(
        &self,
        cursor: Option<&Cursor>,
    ) -> (Vec<StreamMessage>, broadcast::Receiver<StreamMessage>) {
        let mut inner = self.lock();
        let replay = cursor.and_then(|cursor| self.replay(&inner, cursor));
        let initial = match replay {
            Some(messages) => messages,
            None => vec![self.snapshot(&mut inner)],
        };
        (initial, self.sender.subscribe())
    }

    /// Snapshot hiện tại (resync, client lag).
    pub(crate) fn current_snapshot(&self) -> StreamMessage {
        let mut inner = self.lock();
        self.snapshot(&mut inner)
    }

    fn replay(&self, inner: &Inner, cursor: &Cursor) -> Option<Vec<StreamMessage>> {
        if cursor.stream_id != *self.stream_id || cursor.last_applied > inner.sequence {
            return None;
        }
        if cursor.last_applied == inner.sequence {
            return Some(Vec::new());
        }
        let oldest = inner.history.front().map(|(sequence, _)| *sequence)?;
        if cursor.last_applied + 1 < oldest {
            return None;
        }
        Some(
            inner
                .history
                .iter()
                .filter(|(sequence, _)| *sequence > cursor.last_applied)
                .map(|(_, message)| message.clone())
                .collect(),
        )
    }

    fn snapshot(&self, inner: &mut Inner) -> StreamMessage {
        inner.snapshot_version += 1;
        let view = &inner.current;
        let view_connectors = &inner.connectors;
        json!({
            "schema_version": 1,
            "message_type": "snapshot",
            "stream_id": &*self.stream_id,
            "sequence_number": inner.sequence,
            "snapshot_version": inner.snapshot_version,
            "generated_at": utc_text(self.clock.unix_millis()),
            "server_monotonic_ms": self.clock.monotonic_ms(),
            "session": view.session,
            "round": view.round,
            "leaderboard": view.leaderboard,
            // Comment chưa được nối (06); snapshot không chứa effect.
            "recent_comments": [],
            "voice": view.voice,
            "connectors": view_connectors,
        })
        .to_string()
        .into()
    }
}
