//! Boundary parsing và bounded dedup cho `voice-playback-ack` v1.
use super::{OverlayClientId, VoiceJobId};
use live_quiz_connector_core::UtcTimestamp;
use live_quiz_domain::{EventId, RoundId, SessionId};
use serde::{Deserialize, Deserializer};
use std::{
    collections::{HashMap, VecDeque},
    fmt,
};

pub(crate) const MAX_ACK_BYTES: usize = 4096;
pub const MAX_PLAYBACK_ELAPSED_MS: u32 = 30_000;
/// Đủ cho nhiều phiên retry của vài overlay; entry cũ bị evict FIFO, owner vẫn bỏ qua transition lặp.
pub(crate) const ACK_DEDUP_ENTRIES: usize = 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlaybackFailureCode {
    AutoplayBlocked,
    MediaError,
    DecodeError,
    Timeout,
    Muted,
    Interrupted,
}

/// Thời gian phát chỉ dùng audit; không extend deadline của Engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlaybackElapsedMs(u32);
impl PlaybackElapsedMs {
    pub fn new(value: u32) -> Option<Self> {
        (value <= MAX_PLAYBACK_ELAPSED_MS).then_some(Self(value))
    }
    pub fn get(self) -> u32 {
        self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlaybackObservation {
    /// Luôn elapsed 0 theo contract.
    Started,
    Completed {
        elapsed: PlaybackElapsedMs,
    },
    Failed {
        code: PlaybackFailureCode,
        elapsed: PlaybackElapsedMs,
    },
}

/// ACK đã qua schema và boundary checks. `client_id` đã khớp connection authenticate.
/// Owner (Voice/Engine) vẫn quyết định stale/late/terminal; Local API không chuyển state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoicePlaybackAck {
    pub event_id: EventId,
    pub session_id: SessionId,
    pub round_id: RoundId,
    pub voice_job_id: VoiceJobId,
    pub client_id: OverlayClientId,
    pub occurred_at: UtcTimestamp,
    pub observation: PlaybackObservation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
enum WireEventType {
    #[serde(rename = "playback_started")]
    Started,
    #[serde(rename = "playback_completed")]
    Completed,
    #[serde(rename = "playback_failed")]
    Failed,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WireAck {
    schema_version: u64,
    event_id: String,
    event_type: WireEventType,
    session_id: String,
    round_id: String,
    voice_job_id: String,
    client_id: String,
    occurred_at: String,
    playback_elapsed_ms: u64,
    // Có mặt với giá trị null vẫn là lỗi: FailureCode không deserialize từ null.
    #[serde(default, deserialize_with = "present")]
    failure_code: Option<PlaybackFailureCode>,
}
fn present<'de, D: Deserializer<'de>, T: Deserialize<'de>>(d: D) -> Result<Option<T>, D::Error> {
    T::deserialize(d).map(Some)
}

/// Body không khớp schema v1 (400). Không giữ nội dung body để tránh log raw payload.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct MalformedAck;

pub(crate) fn parse_ack(body: &[u8]) -> Result<VoicePlaybackAck, MalformedAck> {
    let wire: WireAck = serde_json::from_slice(body).map_err(|_| MalformedAck)?;
    if wire.schema_version != 1 {
        return Err(MalformedAck);
    }
    let elapsed = u32::try_from(wire.playback_elapsed_ms)
        .ok()
        .and_then(PlaybackElapsedMs::new)
        .ok_or(MalformedAck)?;
    let observation = match (wire.event_type, wire.failure_code) {
        (WireEventType::Started, None) if elapsed.get() == 0 => PlaybackObservation::Started,
        (WireEventType::Completed, None) => PlaybackObservation::Completed { elapsed },
        (WireEventType::Failed, Some(code)) => PlaybackObservation::Failed { code, elapsed },
        _ => return Err(MalformedAck),
    };
    Ok(VoicePlaybackAck {
        event_id: EventId::new(wire.event_id).map_err(|_| MalformedAck)?,
        session_id: SessionId::new(wire.session_id).map_err(|_| MalformedAck)?,
        round_id: RoundId::new(wire.round_id).map_err(|_| MalformedAck)?,
        voice_job_id: VoiceJobId::new(wire.voice_job_id).map_err(|_| MalformedAck)?,
        client_id: OverlayClientId::new(wire.client_id).map_err(|_| MalformedAck)?,
        occurred_at: UtcTimestamp::parse(wire.occurred_at).map_err(|_| MalformedAck)?,
        observation,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DedupVerdict {
    New,
    Duplicate,
    Conflict,
}

type DedupKey = (OverlayClientId, EventId);

/// FIFO bounded map `(client_id, event_id) → ACK`. Chỉ ghi sau khi sink nhận, để retry sau 503
/// không bị nuốt như duplicate.
#[derive(Default)]
pub(crate) struct AckDedup {
    entries: HashMap<DedupKey, VoicePlaybackAck>,
    order: VecDeque<DedupKey>,
}
impl fmt::Debug for AckDedup {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AckDedup")
            .field("entries", &self.entries.len())
            .finish()
    }
}
impl AckDedup {
    pub(crate) fn check(&self, ack: &VoicePlaybackAck) -> DedupVerdict {
        let key = (ack.client_id.clone(), ack.event_id.clone());
        match self.entries.get(&key) {
            None => DedupVerdict::New,
            Some(seen) if seen == ack => DedupVerdict::Duplicate,
            Some(_) => DedupVerdict::Conflict,
        }
    }
    pub(crate) fn record(&mut self, ack: VoicePlaybackAck) {
        let key = (ack.client_id.clone(), ack.event_id.clone());
        if self.entries.insert(key.clone(), ack).is_some() {
            return;
        }
        self.order.push_back(key);
        while self.order.len() > ACK_DEDUP_ENTRIES {
            if let Some(oldest) = self.order.pop_front() {
                self.entries.remove(&oldest);
            }
        }
    }
}
