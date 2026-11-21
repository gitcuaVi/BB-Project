//! 10.04b — Nối Voice Runtime với Engine worker và các port voice của Local API.
//!
//! - Worker sở hữu nhịp: tạo job khi vòng vào `announcing`, kết thúc job khi Engine đã rời
//!   `announcing` (timeout/cancel), áp ACK và gọi `finish_round_voice`.
//! - Provider (blocking, có thể chậm) chạy trên thread riêng; kết quả quay về worker qua queue.
//! - HTTP handler chỉ đọc artifact từ `VoiceQueue` dưới mutex ngắn, không chạm Engine.
use super::worker::Request;
use crate::voice::{
    AckSinkUnavailable, ArtifactLookup, OverlayClientId, PlaybackAckSink, PlaybackObservation,
    ReadyVoiceArtifact, VoiceArtifactSource, VoiceJobId, VoicePlaybackAck,
};
use live_quiz_domain::{RoundId, SessionId};
use live_quiz_voice_runtime::{
    Announcement, ArtifactState, JobId, JobStatus, PlaybackObservation as QueueObservation,
    SpeechSynthesizer, VoiceQueue, encode_wav,
};
use serde_json::{Value, json};
use std::sync::{
    Arc, Mutex, MutexGuard, PoisonError,
    mpsc::{Sender, SyncSender, TrySendError, channel},
};

pub(crate) type SharedQueue = Arc<Mutex<VoiceQueue>>;

pub(crate) fn lock(queue: &SharedQueue) -> MutexGuard<'_, VoiceQueue> {
    queue.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Phần voice của worker. `None` trong worker nghĩa là voice tắt (không provider).
pub(crate) struct VoiceBridge {
    pub(crate) queue: SharedQueue,
    requests: Sender<(JobId, Announcement)>,
    pub(crate) is_ai_voice: bool,
}

impl VoiceBridge {
    /// Thread provider: tạo audio tuần tự, gửi kết quả về worker qua `results`.
    pub(crate) fn spawn(
        synthesizer: Arc<dyn SpeechSynthesizer>,
        results: SyncSender<Request>,
        capacity: usize,
    ) -> std::io::Result<Self> {
        let (requests, jobs) = channel::<(JobId, Announcement)>();
        let is_ai_voice = synthesizer.is_ai_voice();
        std::thread::Builder::new()
            .name("voice-provider".into())
            .spawn(move || {
                // Kết thúc khi worker (và bridge) bị drop.
                while let Ok((id, announcement)) = jobs.recv() {
                    let audio = synthesizer
                        .synthesize(&announcement)
                        .ok()
                        .and_then(|samples| encode_wav(&samples).ok())
                        .ok_or(());
                    if results.send(Request::VoiceGenerated { id, audio }).is_err() {
                        break;
                    }
                }
            })?;
        Ok(Self {
            queue: Arc::new(Mutex::new(VoiceQueue::new(capacity))),
            requests,
            is_ai_voice,
        })
    }

    /// Đồng bộ queue với state vòng của Engine. `announcing` là `(round_id, session, text)` của
    /// vòng đang công bố, nếu có.
    pub(crate) fn sync(
        &self,
        announcing: Option<(String, String, live_quiz_voice_runtime::Announcement)>,
    ) {
        let mut queue = lock(&self.queue);
        let current = announcing.as_ref().map(|(round, _, _)| round.clone());
        // Engine đã rời announcing (timeout/cancel/abort): owner xử lý trước ACK đến muộn.
        for job in queue.open_jobs() {
            if Some(job.as_str()) != current.as_deref() {
                queue.time_out(&job);
            }
        }
        if let Some((round, session, announcement)) = announcing {
            if let Ok(id) = JobId::new(round.clone()) {
                if matches!(queue.artifact(&id), ArtifactState::Unknown) {
                    // Full chỉ xảy ra khi provider kẹt; Engine timeout vẫn kết thúc vòng.
                    let _ = queue.enqueue(id, session, round, announcement);
                }
            }
        }
        if let Some((id, text)) = queue.begin_generation() {
            if self.requests.send((id.clone(), text)).is_err() {
                let _ = queue.finish_generation(&id, Err(()));
            }
        }
        queue.start_next();
    }

    /// Trả `Failed` khi provider lỗi/mute, để worker báo Engine kết thúc announcing ngay.
    pub(crate) fn generated(&self, id: &JobId, audio: Result<Vec<u8>, ()>) -> Option<JobStatus> {
        let mut queue = lock(&self.queue);
        let status = queue.finish_generation(id, audio).ok();
        // Provider rảnh: lấy job kế tiếp ngay.
        if let Some((next, text)) = queue.begin_generation() {
            if self.requests.send((next.clone(), text)).is_err() {
                let _ = queue.finish_generation(&next, Err(()));
            }
        }
        queue.start_next();
        status.filter(|status| *status == JobStatus::Failed)
    }

    /// Áp ACK; trả status mới khi job kết thúc để worker gọi `finish_round_voice`.
    pub(crate) fn observe(&self, id: &JobId, observation: QueueObservation) -> Option<JobStatus> {
        lock(&self.queue).observe(id, observation)
    }

    pub(crate) fn cancel(&self, id: &JobId) {
        lock(&self.queue).cancel(id);
    }

    /// `voice` entity của game-view.
    pub(crate) fn view(&self) -> Value {
        let queue = lock(&self.queue);
        let job = queue
            .open_jobs()
            .first()
            .and_then(|id| queue.job(id).cloned())
            .or_else(|| queue.last_finished().cloned());
        let current = job.map(|job| {
            json!({
                "voice_job_id": job.id.as_str(),
                "round_id": job.round_id,
                "status": job.status.contract_status(),
            })
        });
        json!({"is_ai_voice_enabled": self.is_ai_voice, "current_job": current})
    }
}

/// `VoiceArtifactSource` cho Local API: artifact đã ready/playing từ queue.
pub(crate) struct QueueArtifacts {
    pub(crate) queue: SharedQueue,
}
impl VoiceArtifactSource for QueueArtifacts {
    fn lookup(&self, voice_job_id: &VoiceJobId, _client: &OverlayClientId) -> ArtifactLookup {
        let Ok(id) = JobId::new(voice_job_id.as_str()) else {
            return ArtifactLookup::Unknown;
        };
        let queue = lock(&self.queue);
        match queue.artifact(&id) {
            ArtifactState::Ready(audio) => {
                let Some(job) = queue.job(&id) else {
                    return ArtifactLookup::Unavailable;
                };
                let (Ok(session), Ok(round)) =
                    (SessionId::new(&job.session_id), RoundId::new(&job.round_id))
                else {
                    return ArtifactLookup::Unavailable;
                };
                match ReadyVoiceArtifact::from_wav(&session, &round, voice_job_id.clone(), audio) {
                    Ok(artifact) => ArtifactLookup::Ready(artifact),
                    Err(_) => ArtifactLookup::Unavailable,
                }
            }
            ArtifactState::NotReady => ArtifactLookup::NotReady,
            ArtifactState::Gone => ArtifactLookup::Gone,
            ArtifactState::Unknown => ArtifactLookup::Unknown,
        }
    }
}

/// `PlaybackAckSink` cho Local API: chuyển ACK vào worker (non-blocking).
pub(crate) struct WorkerAcks {
    pub(crate) sender: SyncSender<Request>,
}
impl PlaybackAckSink for WorkerAcks {
    fn submit(&self, ack: VoicePlaybackAck) -> Result<(), AckSinkUnavailable> {
        let Ok(id) = JobId::new(ack.voice_job_id.as_str()) else {
            // ID đã qua boundary của Local API nên luôn hợp lệ; không có gì để chuyển.
            return Ok(());
        };
        let observation = match ack.observation {
            PlaybackObservation::Started => QueueObservation::Started,
            PlaybackObservation::Completed { .. } => QueueObservation::Completed,
            PlaybackObservation::Failed { .. } => QueueObservation::Failed,
        };
        self.sender
            .try_send(Request::VoiceAck { id, observation })
            .map_err(|error| match error {
                TrySendError::Full(_) | TrySendError::Disconnected(_) => AckSinkUnavailable,
            })
    }
}
