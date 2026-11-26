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
    SpeechSynthesizer, VoiceJobRequest, VoiceQueue, encode_wav,
};
use serde_json::{Value, json};
use std::sync::{
    Arc, Mutex, MutexGuard, PoisonError,
    mpsc::{SyncSender, TrySendError, sync_channel},
};

pub(crate) type SharedQueue = Arc<Mutex<VoiceQueue>>;

pub(crate) struct AnnouncingVoice {
    pub(crate) job_id: String,
    pub(crate) round_id: String,
    pub(crate) session_id: String,
    pub(crate) announcement: Announcement,
}

pub(crate) fn lock(queue: &SharedQueue) -> MutexGuard<'_, VoiceQueue> {
    queue.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Phần voice của worker. `None` trong worker nghĩa là voice tắt (không provider).
pub(crate) struct VoiceBridge {
    pub(crate) queue: SharedQueue,
    requests: SyncSender<(JobId, Announcement)>,
    pub(crate) is_ai_voice: bool,
}

impl VoiceBridge {
    pub(crate) fn cancel_all(&self) {
        let mut queue = lock(&self.queue);
        for id in queue.open_jobs() {
            queue.cancel(&id);
        }
    }
    /// Thread provider: tạo audio tuần tự, gửi kết quả về worker qua `results`.
    pub(crate) fn spawn(
        synthesizer: Arc<dyn SpeechSynthesizer>,
        results: SyncSender<Request>,
        capacity: usize,
    ) -> std::io::Result<Self> {
        let capacity = capacity.clamp(1, live_quiz_voice_runtime::queue::DEFAULT_CAPACITY);
        let (requests, jobs) = sync_channel::<(JobId, Announcement)>(capacity);
        let queue = Arc::new(Mutex::new(VoiceQueue::new(capacity)));
        let provider_queue = queue.clone();
        let is_ai_voice = synthesizer.is_ai_voice();
        std::thread::Builder::new()
            .name("voice-provider".into())
            .spawn(move || {
                // Kết thúc khi worker (và bridge) bị drop.
                while let Ok((id, announcement)) = jobs.recv() {
                    // Skip buffered requests retired by an Engine timeout/cancel.
                    if !lock(&provider_queue)
                        .job(&id)
                        .is_some_and(|job| job.status == JobStatus::Generating)
                    {
                        continue;
                    }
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
            queue,
            requests,
            is_ai_voice,
        })
    }

    /// Synchronize the current Engine job; round identity is independent from replay identity.
    pub(crate) fn sync(&self, announcing: Option<AnnouncingVoice>) -> Option<JobId> {
        let mut queue = lock(&self.queue);
        let current = announcing.as_ref().map(|voice| voice.job_id.clone());
        // Engine đã rời announcing (timeout/cancel/abort): owner xử lý trước ACK đến muộn.
        for job in queue.open_jobs() {
            if Some(job.as_str()) != current.as_deref() {
                queue.time_out(&job);
            }
        }
        if let Some(voice) = announcing {
            if let (Ok(id), Ok(root)) = (JobId::new(voice.job_id), JobId::new(&voice.round_id)) {
                if matches!(queue.artifact(&id), ArtifactState::Unknown) {
                    // Full chỉ xảy ra khi provider kẹt; Engine timeout vẫn kết thúc vòng.
                    let replay_of = (id != root).then_some(root);
                    let _ = queue.enqueue_job(VoiceJobRequest {
                        id,
                        session_id: voice.session_id,
                        round_id: voice.round_id,
                        announcement: voice.announcement,
                        replay_of,
                    });
                }
            }
        }
        if let Some((id, text)) = queue.begin_generation() {
            if self.requests.try_send((id.clone(), text)).is_err() {
                let _ = queue.finish_generation(&id, Err(()));
            }
        }
        queue.start_next();
        // Retry notification after a store error, only for the current announcing job.
        queue
            .last_finished()
            .filter(|job| {
                Some(job.id.as_str()) == current.as_deref() && job.status == JobStatus::Failed
            })
            .map(|job| job.id.clone())
    }

    /// Trả `Failed` khi provider lỗi/mute, để worker báo Engine kết thúc announcing ngay.
    pub(crate) fn generated(&self, id: &JobId, audio: Result<Vec<u8>, ()>) -> Option<JobStatus> {
        let mut queue = lock(&self.queue);
        let status = queue.finish_generation(id, audio).ok();
        // Provider rảnh: lấy job kế tiếp ngay.
        if let Some((next, text)) = queue.begin_generation() {
            if self.requests.try_send((next.clone(), text)).is_err() {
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

    pub(crate) fn cancel_round(&self, round: &RoundId) {
        let mut queue = lock(&self.queue);
        for id in queue.open_jobs() {
            if queue
                .job(&id)
                .is_some_and(|job| job.round_id == round.as_str())
            {
                queue.cancel(&id);
            }
        }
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

#[cfg(test)]
mod tests {
    use super::*;
    use live_quiz_domain::{Count, RoundCounts, RoundResult};
    use live_quiz_voice_runtime::{SynthesisError, announce};
    use std::sync::{
        Condvar,
        atomic::{AtomicUsize, Ordering},
        mpsc::sync_channel,
    };
    use std::time::Duration;

    struct Stalled {
        started: SyncSender<()>,
        release: Arc<(Mutex<bool>, Condvar)>,
        calls: AtomicUsize,
    }
    impl SpeechSynthesizer for Stalled {
        fn synthesize(&self, _: &Announcement) -> Result<Vec<i16>, SynthesisError> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            let _ = self.started.try_send(());
            let (released, wake) = &*self.release;
            let released = released.lock().unwrap_or_else(PoisonError::into_inner);
            let _released = wake
                .wait_while(released, |released| !*released)
                .unwrap_or_else(PoisonError::into_inner);
            Ok(vec![1; 240])
        }
        fn is_ai_voice(&self) -> bool {
            true
        }
    }

    #[test]
    fn stalled_provider_has_bounded_backlog_and_discards_cancelled_jobs()
    -> Result<(), Box<dyn std::error::Error>> {
        let text = announce(&RoundResult::new(
            "LIGHTER".into(),
            None,
            None,
            RoundCounts {
                correct_users_count: Count::new(0)?,
                unique_participants_count: Count::new(0)?,
                accepted_comment_count: Count::new(0)?,
            },
        )?);
        let (started, entered) = sync_channel(4);
        let release = Arc::new((Mutex::new(false), Condvar::new()));
        let provider = Arc::new(Stalled {
            started,
            release: release.clone(),
            calls: AtomicUsize::new(0),
        });
        let (results, generated) = sync_channel(8);
        let bridge = VoiceBridge::spawn(provider.clone(), results, 2)?;
        let _ = bridge.sync(Some(AnnouncingVoice {
            job_id: "round-0".into(),
            round_id: "round-0".into(),
            session_id: "session".into(),
            announcement: text.clone(),
        }));
        entered.recv_timeout(Duration::from_secs(2))?;
        for round in 1..=3 {
            let _ = bridge.sync(None);
            let failed = bridge.sync(Some(AnnouncingVoice {
                job_id: format!("round-{round}"),
                round_id: format!("round-{round}"),
                session_id: "session".into(),
                announcement: text.clone(),
            }));
            assert_eq!(failed.is_some(), round == 3);
        }
        let saturated_status = bridge.view()["current_job"]["status"].clone();
        let _ = bridge.sync(None);
        drop(bridge);
        *release.0.lock().unwrap_or_else(PoisonError::into_inner) = true;
        release.1.notify_all();
        // Bridge drop closes the job channel; wait for its sender to close so this assertion
        // covers all queued jobs, without sleeps or racing the provider thread.
        loop {
            match generated.recv_timeout(Duration::from_secs(2)) {
                Ok(_) => {}
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
                Err(error) => return Err(error.into()),
            }
        }
        assert_eq!(saturated_status, "failed");
        assert_eq!(provider.calls.load(Ordering::SeqCst), 1);
        Ok(())
    }
}
