//! Voice playback v1 (05.01c): GET/HEAD manifest và WAV, POST ACK theo
//! `contracts/events/voice-playback.v1.md`. Local API chỉ kiểm boundary và chuyển ACK cho owner;
//! queue/TTL/tombstone thuộc producer (10.04), token/role thuộc authenticator (05.02).
//! Không có authenticator và producer thì mọi route trả 503 (fail closed).
mod ack;
mod artifact;
mod http;
mod ids;
#[cfg(test)]
mod tests;

pub use ack::{
    MAX_PLAYBACK_ELAPSED_MS, PlaybackElapsedMs, PlaybackFailureCode, PlaybackObservation,
    VoicePlaybackAck,
};
pub use artifact::{ArtifactError, MAX_SAMPLE_COUNT, MAX_WAV_BYTES, ReadyVoiceArtifact};
pub(crate) use http::routes;
pub use ids::{OverlayClientId, VoiceJobId};

use std::{
    fmt,
    sync::{Arc, Mutex},
};

/// Kết quả xác thực bearer token. Token không bao giờ nằm trong query, manifest, log.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlayAuthRejection {
    /// Token không hợp lệ hoặc hết hạn (401).
    Unauthenticated,
    /// Token hợp lệ nhưng không phải overlay role (403).
    WrongRole,
}

/// Port do 05.02 implement. Phải không blocking: được gọi trên async executor.
pub trait OverlayAuthenticator: Send + Sync + 'static {
    fn authenticate_overlay(&self, bearer: &str) -> Result<OverlayClientId, OverlayAuthRejection>;
}

/// Trạng thái artifact theo góc nhìn producer; map trực tiếp sang HTTP status của contract.
#[derive(Debug, Clone)]
pub enum ArtifactLookup {
    Ready(ReadyVoiceArtifact),
    /// Job chưa từng biết (404).
    Unknown,
    /// Job biết nhưng artifact chưa ready (409).
    NotReady,
    /// Hết hạn, evicted hoặc terminal còn tombstone (410).
    Gone,
    /// Client không phải playback owner hiện tại (403).
    NotOwner,
    /// Producer chưa khởi tạo hoặc đang dừng (503).
    Unavailable,
}

/// Port do Voice Runtime 10.04 implement. Phải không blocking; không tải lại từ Internet.
pub trait VoiceArtifactSource: Send + Sync + 'static {
    fn lookup(&self, voice_job_id: &VoiceJobId, client: &OverlayClientId) -> ArtifactLookup;
}

/// Owner không nhận ACK lúc này (ví dụ queue đầy/đã đóng) → 503, client retry cùng event_id.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AckSinkUnavailable;

/// Port nhận observation. Owner tự bỏ qua stale/late/terminal ACK; mọi Ok đều trả 204.
/// Phải không blocking: nên `try_send` vào bounded channel của owner.
pub trait PlaybackAckSink: Send + Sync + 'static {
    fn submit(&self, ack: VoicePlaybackAck) -> Result<(), AckSinkUnavailable>;
}

/// Cấu hình voice routes. Chỉ tạo được khi có đủ auth, producer và ACK owner.
#[derive(Clone)]
pub struct VoicePlayback {
    authenticator: Arc<dyn OverlayAuthenticator>,
    artifacts: Arc<dyn VoiceArtifactSource>,
    acks: Arc<dyn PlaybackAckSink>,
    dedup: Arc<Mutex<ack::AckDedup>>,
}
impl fmt::Debug for VoicePlayback {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VoicePlayback").finish_non_exhaustive()
    }
}
impl VoicePlayback {
    pub fn new(
        authenticator: Arc<dyn OverlayAuthenticator>,
        artifacts: Arc<dyn VoiceArtifactSource>,
        acks: Arc<dyn PlaybackAckSink>,
    ) -> Self {
        Self {
            authenticator,
            artifacts,
            acks,
            dedup: Arc::default(),
        }
    }
}
