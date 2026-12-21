//! Luồng state một lần chạy: sequence tăng dần, history bounded để replay, broadcast bounded.
use super::view::{GameView, derive_effects};
use crate::commands::{RuntimeClock, utc_text};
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
    history: VecDeque<(u64, StreamMessage)>,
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
            // Comment/connector chưa được nối (06/09); snapshot không chứa effect.
            "recent_comments": [],
            "voice": view.voice,
            "connectors": [],
        })
        .to_string()
        .into()
    }
}
