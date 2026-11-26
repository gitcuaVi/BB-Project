//! 10.04 — Voice job queue. Pure state machine, không thread/timer/network:
//! owner (Engine worker) gọi hàm theo thứ tự và tự lo deadline (Engine timeout là authoritative).
//!
//! queued → generating → ready → playing → completed | failed | cancelled | timed_out.
//! Strict FIFO: chỉ job đầu hàng được phát, một job `playing` tại một thời điểm.
use crate::template::Announcement;
use std::collections::VecDeque;
use std::sync::Arc;

pub const MAX_JOB_ID_CHARS: usize = 256;
/// Job chưa kết thúc tối đa; đầy → từ chối thay vì giữ backlog audio vô hạn.
pub const DEFAULT_CAPACITY: usize = 8;
/// ID đã kết thúc được nhớ để dedup/tombstone (Local API trả 410).
const FINISHED_MEMORY: usize = 256;
/// Job đã kết thúc giữ announcement để replay.
const REPLAYABLE_MEMORY: usize = 32;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct JobId(String);
impl JobId {
    pub fn new(value: impl Into<String>) -> Result<Self, QueueError> {
        let value = value.into();
        if value.is_empty() || value.chars().count() > MAX_JOB_ID_CHARS {
            return Err(QueueError::InvalidId);
        }
        Ok(Self(value))
    }
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobStatus {
    Queued,
    Generating,
    Ready,
    Playing,
    Completed,
    Failed,
    Cancelled,
    TimedOut,
}
impl JobStatus {
    pub fn is_terminal(self) -> bool {
        matches!(
            self,
            Self::Completed | Self::Failed | Self::Cancelled | Self::TimedOut
        )
    }
    /// Giá trị `voice_job.status` của contract game-view; `ready` hiển thị là `generating`
    /// vì contract không có state ready (artifact phải ready trước khi publish playing).
    pub fn contract_status(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Generating | Self::Ready => "generating",
            Self::Playing => "playing",
            Self::Completed => "completed",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
            Self::TimedOut => "timed_out",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QueueError {
    InvalidId,
    Full,
    UnknownJob,
    NotReplayable,
}

impl std::fmt::Display for QueueError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::InvalidId => "voice job id must be 1..=256 characters",
            Self::Full => "voice queue is full",
            Self::UnknownJob => "voice job is not in the expected state",
            Self::NotReplayable => "voice job is not available for replay",
        })
    }
}
impl std::error::Error for QueueError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnqueueOutcome {
    Queued,
    /// Cùng ID đang trong hàng đợi hoặc đã kết thúc: không tạo job thứ hai.
    Duplicate,
}

/// Observation từ Overlay (đã qua boundary của Local API).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaybackObservation {
    Started,
    Completed,
    Failed,
}

#[derive(Debug, Clone)]
pub struct VoiceJob {
    pub id: JobId,
    pub session_id: String,
    pub round_id: String,
    pub announcement: Announcement,
    /// Job gốc khi đây là replay.
    pub replay_of: Option<JobId>,
    pub status: JobStatus,
    /// WAV hoàn chỉnh, có khi `ready`/`playing`.
    pub audio: Option<Arc<[u8]>>,
    /// Overlay đã báo bắt đầu phát.
    pub playback_started: bool,
}

/// An Engine-owned identity can enqueue a replay even after volatile history was lost.
#[derive(Debug, Clone)]
pub struct VoiceJobRequest {
    pub id: JobId,
    pub session_id: String,
    pub round_id: String,
    pub announcement: Announcement,
    pub replay_of: Option<JobId>,
}

/// Kết quả tra artifact cho Local API.
#[derive(Debug, Clone)]
pub enum ArtifactState {
    Ready(Arc<[u8]>),
    NotReady,
    Gone,
    Unknown,
}

#[derive(Debug)]
pub struct VoiceQueue {
    capacity: usize,
    active: VecDeque<VoiceJob>,
    finished_ids: VecDeque<JobId>,
    replayable: VecDeque<VoiceJob>,
}

impl VoiceQueue {
    pub fn enqueue_job(&mut self, request: VoiceJobRequest) -> Result<EnqueueOutcome, QueueError> {
        if request.replay_of.as_ref() == Some(&request.id) {
            return Err(QueueError::InvalidId);
        }
        self.push(
            request.id,
            request.session_id,
            request.round_id,
            request.announcement,
            request.replay_of,
        )
    }
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity: capacity.max(1),
            active: VecDeque::new(),
            finished_ids: VecDeque::new(),
            replayable: VecDeque::new(),
        }
    }

    pub fn job(&self, id: &JobId) -> Option<&VoiceJob> {
        self.active.iter().find(|job| &job.id == id)
    }

    /// Job đang phát (tối đa một).
    pub fn playing(&self) -> Option<&VoiceJob> {
        self.active
            .front()
            .filter(|job| job.status == JobStatus::Playing)
    }

    /// ID các job chưa kết thúc, theo thứ tự FIFO.
    pub fn open_jobs(&self) -> Vec<JobId> {
        self.active.iter().map(|job| job.id.clone()).collect()
    }

    /// Job kết thúc gần nhất (để publish status cuối cho Overlay dừng phát).
    pub fn last_finished(&self) -> Option<&VoiceJob> {
        self.replayable.back()
    }

    pub fn len(&self) -> usize {
        self.active.len()
    }
    pub fn is_empty(&self) -> bool {
        self.active.is_empty()
    }

    pub fn enqueue(
        &mut self,
        id: JobId,
        session_id: impl Into<String>,
        round_id: impl Into<String>,
        announcement: Announcement,
    ) -> Result<EnqueueOutcome, QueueError> {
        self.push(id, session_id.into(), round_id.into(), announcement, None)
    }

    fn push(
        &mut self,
        id: JobId,
        session_id: String,
        round_id: String,
        announcement: Announcement,
        replay_of: Option<JobId>,
    ) -> Result<EnqueueOutcome, QueueError> {
        if self.job(&id).is_some() || self.finished_ids.contains(&id) {
            return Ok(EnqueueOutcome::Duplicate);
        }
        if self.active.len() >= self.capacity {
            return Err(QueueError::Full);
        }
        self.active.push_back(VoiceJob {
            id,
            session_id,
            round_id,
            announcement,
            replay_of,
            status: JobStatus::Queued,
            audio: None,
            playback_started: false,
        });
        Ok(EnqueueOutcome::Queued)
    }

    /// Job kế tiếp cần tạo audio (FIFO, một job generating tại một thời điểm).
    pub fn begin_generation(&mut self) -> Option<(JobId, Announcement)> {
        if self
            .active
            .iter()
            .any(|job| job.status == JobStatus::Generating)
        {
            return None;
        }
        let job = self
            .active
            .iter_mut()
            .find(|job| job.status == JobStatus::Queued)?;
        job.status = JobStatus::Generating;
        Some((job.id.clone(), job.announcement.clone()))
    }

    /// Kết quả tạo audio. Lỗi → job `failed` và bị bỏ để hàng đợi chạy tiếp.
    pub fn finish_generation(
        &mut self,
        id: &JobId,
        audio: Result<Vec<u8>, ()>,
    ) -> Result<JobStatus, QueueError> {
        let job = self
            .active
            .iter_mut()
            .find(|job| &job.id == id && job.status == JobStatus::Generating)
            .ok_or(QueueError::UnknownJob)?;
        match audio {
            Ok(bytes) => {
                job.audio = Some(bytes.into());
                job.status = JobStatus::Ready;
                Ok(JobStatus::Ready)
            }
            Err(()) => {
                self.finish(id, JobStatus::Failed);
                Ok(JobStatus::Failed)
            }
        }
    }

    /// Bắt đầu job đầu hàng nếu đã ready và chưa có job đang phát. Trả job vừa chuyển `playing`
    /// để owner publish `voice_updated`.
    pub fn start_next(&mut self) -> Option<&VoiceJob> {
        let head = self.active.front_mut()?;
        if head.status != JobStatus::Ready {
            return None;
        }
        head.status = JobStatus::Playing;
        self.active.front()
    }

    /// Áp ACK của Overlay. Chỉ job đang phát và đúng ID được chuyển; ACK stale/lặp/sau khi kết
    /// thúc bị bỏ qua (trả `None`). Failed có thể tới trước Started.
    pub fn observe(&mut self, id: &JobId, observation: PlaybackObservation) -> Option<JobStatus> {
        let head = self.active.front_mut()?;
        if &head.id != id || head.status != JobStatus::Playing {
            return None;
        }
        match observation {
            PlaybackObservation::Started => {
                if head.playback_started {
                    return None;
                }
                head.playback_started = true;
                Some(JobStatus::Playing)
            }
            PlaybackObservation::Completed if head.playback_started => {
                self.finish(id, JobStatus::Completed);
                Some(JobStatus::Completed)
            }
            // Completed trước Started là reordered/invalid: không kết thúc job.
            PlaybackObservation::Completed => None,
            PlaybackObservation::Failed => {
                self.finish(id, JobStatus::Failed);
                Some(JobStatus::Failed)
            }
        }
    }

    /// Hủy (operator/Engine). Job đã kết thúc không đổi.
    pub fn cancel(&mut self, id: &JobId) -> Option<JobStatus> {
        self.job(id)?;
        self.finish(id, JobStatus::Cancelled);
        Some(JobStatus::Cancelled)
    }

    /// Engine deadline đã qua: owner xử lý trước ACK đến muộn.
    pub fn time_out(&mut self, id: &JobId) -> Option<JobStatus> {
        self.job(id)?;
        self.finish(id, JobStatus::TimedOut);
        Some(JobStatus::TimedOut)
    }

    /// Tạo job mới phát lại announcement của job đã kết thúc; không dùng lại artifact ID.
    pub fn replay(&mut self, original: &JobId) -> Result<JobId, QueueError> {
        let source = self
            .replayable
            .iter()
            .find(|job| &job.id == original)
            .cloned()
            .ok_or(QueueError::NotReplayable)?;
        let root = source
            .replay_of
            .clone()
            .unwrap_or_else(|| source.id.clone());
        let attempt = self
            .finished_ids
            .iter()
            .chain(self.active.iter().map(|job| &job.id))
            .filter(|id| {
                id.as_str()
                    .starts_with(&format!("{}#replay", root.as_str()))
            })
            .count()
            + 1;
        let id = JobId::new(format!("{}#replay{attempt}", root.as_str()))?;
        self.push(
            id.clone(),
            source.session_id,
            source.round_id,
            source.announcement,
            Some(root),
        )?;
        Ok(id)
    }

    pub fn artifact(&self, id: &JobId) -> ArtifactState {
        if let Some(job) = self.job(id) {
            return match (&job.audio, job.status) {
                (Some(audio), JobStatus::Ready | JobStatus::Playing) => {
                    ArtifactState::Ready(audio.clone())
                }
                _ => ArtifactState::NotReady,
            };
        }
        if self.finished_ids.contains(id) {
            ArtifactState::Gone
        } else {
            ArtifactState::Unknown
        }
    }

    fn finish(&mut self, id: &JobId, status: JobStatus) {
        let Some(index) = self.active.iter().position(|job| &job.id == id) else {
            return;
        };
        let Some(mut job) = self.active.remove(index) else {
            return;
        };
        job.status = status;
        // Artifact không giữ sau khi kết thúc (Local API trả 410 Gone).
        job.audio = None;
        self.finished_ids.push_back(job.id.clone());
        while self.finished_ids.len() > FINISHED_MEMORY {
            self.finished_ids.pop_front();
        }
        self.replayable.push_back(job);
        while self.replayable.len() > REPLAYABLE_MEMORY {
            self.replayable.pop_front();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::template::announce;
    use live_quiz_domain::{Count, RoundCounts, RoundResult};
    type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

    fn announcement() -> TestResult<Announcement> {
        let counts = RoundCounts {
            correct_users_count: Count::new(0)?,
            unique_participants_count: Count::new(0)?,
            accepted_comment_count: Count::new(0)?,
        };
        Ok(announce(&RoundResult::new(
            "LIGHTER".into(),
            None,
            None,
            counts,
        )?))
    }
    fn id(value: &str) -> TestResult<JobId> {
        Ok(JobId::new(value)?)
    }
    fn ready(queue: &mut VoiceQueue) -> TestResult<JobId> {
        let (job, _) = queue.begin_generation().ok_or("nothing to generate")?;
        queue.finish_generation(&job, Ok(vec![1, 2, 3]))?;
        Ok(job)
    }

    #[test]
    fn jobs_flow_through_states_in_strict_fifo_without_overlap() -> TestResult {
        let mut queue = VoiceQueue::new(DEFAULT_CAPACITY);
        queue.enqueue(id("round-1")?, "s", "round-1", announcement()?)?;
        queue.enqueue(id("round-2")?, "s", "round-2", announcement()?)?;
        let (first, generated) = queue.begin_generation().ok_or("generate")?;
        let text = generated.text();
        assert_eq!(first, id("round-1")?);
        assert!(text.starts_with("Đáp án đúng là LIGHTER"));
        // Một job generating tại một thời điểm.
        assert!(queue.begin_generation().is_none());
        assert!(matches!(queue.artifact(&first), ArtifactState::NotReady));
        queue.finish_generation(&first, Ok(vec![9]))?;
        let second = ready(&mut queue)?;
        assert_eq!(
            queue.start_next().map(|job| job.id.clone()),
            Some(first.clone())
        );
        // Job thứ hai ready nhưng không phát chồng.
        assert!(queue.start_next().is_none());
        assert!(matches!(queue.artifact(&second), ArtifactState::Ready(_)));
        assert_eq!(
            queue.observe(&first, PlaybackObservation::Started),
            Some(JobStatus::Playing)
        );
        assert_eq!(
            queue.observe(&first, PlaybackObservation::Completed),
            Some(JobStatus::Completed)
        );
        assert!(matches!(queue.artifact(&first), ArtifactState::Gone));
        assert_eq!(queue.start_next().map(|job| job.id.clone()), Some(second));
        Ok(())
    }

    #[test]
    fn acks_are_ignored_when_stale_duplicate_reordered_or_after_terminal() -> TestResult {
        let mut queue = VoiceQueue::new(DEFAULT_CAPACITY);
        queue.enqueue(id("j1")?, "s", "r", announcement()?)?;
        let job = ready(&mut queue)?;
        // Chưa playing: ACK bị bỏ.
        assert_eq!(queue.observe(&job, PlaybackObservation::Started), None);
        queue.start_next();
        assert_eq!(
            queue.observe(&id("other")?, PlaybackObservation::Started),
            None
        );
        // Completed trước Started không kết thúc job.
        assert_eq!(queue.observe(&job, PlaybackObservation::Completed), None);
        assert_eq!(
            queue.observe(&job, PlaybackObservation::Started),
            Some(JobStatus::Playing)
        );
        assert_eq!(queue.observe(&job, PlaybackObservation::Started), None);
        // Engine timeout thắng ACK đến muộn.
        assert_eq!(queue.time_out(&job), Some(JobStatus::TimedOut));
        assert_eq!(queue.observe(&job, PlaybackObservation::Completed), None);
        assert_eq!(queue.cancel(&job), None);
        Ok(())
    }

    #[test]
    fn failures_before_start_dedup_capacity_and_unknown_artifacts() -> TestResult {
        let mut queue = VoiceQueue::new(2);
        queue.enqueue(id("a")?, "s", "r", announcement()?)?;
        assert_eq!(
            queue.enqueue(id("a")?, "s", "r", announcement()?)?,
            EnqueueOutcome::Duplicate
        );
        queue.enqueue(id("b")?, "s", "r", announcement()?)?;
        assert_eq!(
            queue.enqueue(id("c")?, "s", "r", announcement()?),
            Err(QueueError::Full)
        );
        // Tạo audio lỗi: job failed, hàng đợi chạy tiếp.
        let (a, _) = queue.begin_generation().ok_or("generate")?;
        assert_eq!(queue.finish_generation(&a, Err(()))?, JobStatus::Failed);
        assert_eq!(
            queue.enqueue(id("a")?, "s", "r", announcement()?)?,
            EnqueueOutcome::Duplicate
        );
        let b = ready(&mut queue)?;
        queue.start_next();
        // Autoplay bị chặn: failed trước started.
        assert_eq!(
            queue.observe(&b, PlaybackObservation::Failed),
            Some(JobStatus::Failed)
        );
        assert!(queue.is_empty());
        assert!(matches!(
            queue.artifact(&id("never")?),
            ArtifactState::Unknown
        ));
        assert_eq!(JobId::new(""), Err(QueueError::InvalidId));
        assert_eq!(JobId::new("x".repeat(257)), Err(QueueError::InvalidId));
        Ok(())
    }

    #[test]
    fn replay_creates_a_new_linked_job_and_never_reuses_the_artifact_id() -> TestResult {
        let mut queue = VoiceQueue::new(DEFAULT_CAPACITY);
        queue.enqueue(id("round-1")?, "s", "round-1", announcement()?)?;
        assert_eq!(
            queue.replay(&id("round-1")?),
            Err(QueueError::NotReplayable)
        );
        let job = ready(&mut queue)?;
        queue.start_next();
        queue.observe(&job, PlaybackObservation::Started);
        queue.observe(&job, PlaybackObservation::Completed);
        let replay = queue.replay(&job)?;
        assert_eq!(replay.as_str(), "round-1#replay1");
        let queued = queue.job(&replay).ok_or("replay job")?;
        assert_eq!(queued.replay_of, Some(job.clone()));
        assert_eq!(queued.status, JobStatus::Queued);
        assert_eq!(queued.announcement.text(), announcement()?.text());
        assert_eq!(queue.replay(&job)?.as_str(), "round-1#replay2");
        assert_eq!(JobStatus::Ready.contract_status(), "generating");
        assert_eq!(JobStatus::TimedOut.contract_status(), "timed_out");
        Ok(())
    }
}
