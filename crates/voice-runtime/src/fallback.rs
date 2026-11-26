//! 10.05 — Fallback và circuit breaker.
//!
//! `FallbackSynthesizer` bọc provider chính (OpenAI 10.03, khi có) với:
//! - timeout budget cho mỗi job: quá hạn thì dùng clip, vòng không bị chặn;
//! - circuit breaker: sau N lỗi liên tiếp bỏ qua provider trong cooldown, rồi half-open thử
//!   một job; thành công thì đóng lại;
//! - clip ghi sẵn theo loại announcement (có/không người thắng), mặc định là chime sinh sẵn;
//! - emergency mute và manual reset; health snapshot cho Studio.
use crate::synth::{SpeechSynthesizer, SynthesisError};
use crate::template::{Announcement, AnnouncementKind};
use crate::wav::{SAMPLE_RATE_HZ, WavError, decode_wav};
use std::sync::{
    Arc, Mutex, PoisonError,
    atomic::{AtomicBool, AtomicU64, Ordering},
    mpsc::sync_channel,
};
use std::time::Duration;

/// Clip ghi sẵn. Provider dự phòng cuối cùng: không cần network, không đọc tên.
#[derive(Debug, Clone)]
pub struct ClipLibrary {
    winner: Arc<[i16]>,
    no_winner: Arc<[i16]>,
}
impl ClipLibrary {
    /// Clip từ file WAV canonical (PCM s16le mono 24 kHz) do app cung cấp.
    pub fn from_wavs(winner: &[u8], no_winner: &[u8]) -> Result<Self, WavError> {
        Ok(Self {
            winner: decode_wav(winner)?.into(),
            no_winner: decode_wav(no_winner)?.into(),
        })
    }

    /// Chime sinh sẵn: hai nốt đi lên khi có người thắng, một nốt khi không ai đúng.
    pub fn chimes() -> Self {
        Self {
            winner: [chime(880.0, 180), chime(1320.0, 260)].concat().into(),
            no_winner: chime(660.0, 300).into(),
        }
    }

    pub fn clip(&self, kind: AnnouncementKind) -> Vec<i16> {
        match kind {
            AnnouncementKind::Winner => self.winner.to_vec(),
            AnnouncementKind::NoWinner => self.no_winner.to_vec(),
        }
    }
}

/// Sine có envelope giảm dần để không "click" ở cuối.
fn chime(frequency: f64, millis: u32) -> Vec<i16> {
    let samples = SAMPLE_RATE_HZ / 1000 * millis;
    (0..samples)
        .map(|index| {
            let t = f64::from(index) / f64::from(SAMPLE_RATE_HZ);
            let envelope = 1.0 - f64::from(index) / f64::from(samples);
            let value = (t * frequency * std::f64::consts::TAU).sin() * envelope * 0.35;
            // |value| ≤ 0.35 nên phép nhân luôn nằm trong i16.
            (value * f64::from(i16::MAX)) as i16
        })
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BreakerState {
    Closed,
    Open,
    HalfOpen,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BreakerPolicy {
    pub failure_threshold: u32,
    pub cooldown: Duration,
    /// Thời gian tối đa cho provider chính mỗi job.
    pub job_budget: Duration,
}
impl Default for BreakerPolicy {
    fn default() -> Self {
        Self {
            failure_threshold: 3,
            cooldown: Duration::from_secs(30),
            job_budget: Duration::from_secs(5),
        }
    }
}

/// Health cho Studio (10.05): không chứa text, tên hay secret.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VoiceHealth {
    pub breaker: BreakerState,
    pub consecutive_failures: u32,
    pub last_failure: Option<SynthesisError>,
    pub muted: bool,
    pub fallback_jobs_total: u64,
}

#[derive(Debug)]
struct Breaker {
    state: BreakerState,
    failures: u32,
    open_until_ms: u64,
    last_failure: Option<SynthesisError>,
}

/// A timeout stops waiting, but the provider may still be running. Retain its slot until
/// that call actually returns (or unwinds), including across manual breaker resets.
struct PrimaryLease(Arc<AtomicBool>);
impl Drop for PrimaryLease {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

pub struct FallbackSynthesizer {
    primary: Option<Arc<dyn SpeechSynthesizer>>,
    clips: ClipLibrary,
    policy: BreakerPolicy,
    breaker: Mutex<Breaker>,
    muted: AtomicBool,
    fallback_jobs: AtomicU64,
    now_ms: Arc<dyn Fn() -> u64 + Send + Sync>,
    primary_busy: Arc<AtomicBool>,
}
impl std::fmt::Debug for FallbackSynthesizer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FallbackSynthesizer")
            .field("health", &self.health())
            .finish_non_exhaustive()
    }
}

impl FallbackSynthesizer {
    /// `primary = None`: chỉ phát clip (ví dụ chưa có API key cho 10.03).
    /// `now_ms`: monotonic clock cho cooldown, inject để test deterministic.
    pub fn new(
        primary: Option<Arc<dyn SpeechSynthesizer>>,
        clips: ClipLibrary,
        policy: BreakerPolicy,
        now_ms: Arc<dyn Fn() -> u64 + Send + Sync>,
    ) -> Self {
        Self {
            primary,
            clips,
            policy,
            breaker: Mutex::new(Breaker {
                state: BreakerState::Closed,
                failures: 0,
                open_until_ms: 0,
                last_failure: None,
            }),
            muted: AtomicBool::new(false),
            fallback_jobs: AtomicU64::new(0),
            now_ms,
            primary_busy: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn health(&self) -> VoiceHealth {
        let breaker = self.lock();
        VoiceHealth {
            breaker: breaker.state,
            consecutive_failures: breaker.failures,
            last_failure: breaker.last_failure,
            muted: self.muted.load(Ordering::SeqCst),
            fallback_jobs_total: self.fallback_jobs.load(Ordering::SeqCst),
        }
    }

    /// Emergency mute: job mới thất bại ngay (Engine chuyển showing_result), không phát gì.
    pub fn set_muted(&self, muted: bool) {
        self.muted.store(muted, Ordering::SeqCst);
    }

    /// Manual retry: đóng breaker để job kế tiếp thử lại provider chính.
    pub fn reset(&self) {
        let mut breaker = self.lock();
        breaker.state = BreakerState::Closed;
        breaker.failures = 0;
        breaker.last_failure = None;
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Breaker> {
        self.breaker.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Có được gọi provider chính không; chuyển Open → HalfOpen khi hết cooldown.
    fn admit(&self) -> bool {
        let mut breaker = self.lock();
        match breaker.state {
            BreakerState::Closed => true,
            BreakerState::Open if (self.now_ms)() >= breaker.open_until_ms => {
                breaker.state = BreakerState::HalfOpen;
                true
            }
            BreakerState::Open => false,
            // Chỉ một job thử trong half-open; job khác dùng clip.
            BreakerState::HalfOpen => false,
        }
    }

    fn record(&self, outcome: Result<(), SynthesisError>) {
        let mut breaker = self.lock();
        match outcome {
            Ok(()) => {
                breaker.state = BreakerState::Closed;
                breaker.failures = 0;
            }
            Err(error) => {
                breaker.failures = breaker.failures.saturating_add(1);
                breaker.last_failure = Some(error);
                if breaker.state == BreakerState::HalfOpen
                    || breaker.failures >= self.policy.failure_threshold
                {
                    breaker.state = BreakerState::Open;
                    let cooldown =
                        u64::try_from(self.policy.cooldown.as_millis()).unwrap_or(u64::MAX);
                    breaker.open_until_ms = (self.now_ms)().saturating_add(cooldown);
                }
            }
        }
    }

    /// Gọi provider chính trên thread riêng với deadline. Tối đa một call còn sống, kể cả
    /// sau timeout hoặc reset; call chưa kết thúc giữ slot để không tích lũy thread treo.
    fn call_primary(
        &self,
        primary: &Arc<dyn SpeechSynthesizer>,
        announcement: &Announcement,
    ) -> Result<Vec<i16>, SynthesisError> {
        self.primary_busy
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .map_err(|_| SynthesisError::Timeout)?;
        let lease = PrimaryLease(self.primary_busy.clone());
        let (sender, receiver) = sync_channel(1);
        let provider = primary.clone();
        let announcement = announcement.clone();
        std::thread::Builder::new()
            .name("voice-primary".into())
            .spawn(move || {
                let result = provider.synthesize(&announcement);
                drop(lease);
                // Receiver is gone if this call already exceeded its budget.
                let _ = sender.send(result);
            })
            .map_err(|_| SynthesisError::Unavailable)?;
        match receiver.recv_timeout(self.policy.job_budget) {
            Ok(result) => result,
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => Err(SynthesisError::Timeout),
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                Err(SynthesisError::Unavailable)
            }
        }
    }
}

impl SpeechSynthesizer for FallbackSynthesizer {
    fn synthesize(&self, announcement: &Announcement) -> Result<Vec<i16>, SynthesisError> {
        if self.muted.load(Ordering::SeqCst) {
            return Err(SynthesisError::Muted);
        }
        if let Some(primary) = self.primary.as_ref().filter(|_| self.admit()) {
            let result = self
                .call_primary(primary, announcement)
                .and_then(|samples| {
                    let valid = !samples.is_empty() && samples.len() <= crate::wav::MAX_SAMPLES;
                    if valid {
                        Ok(samples)
                    } else {
                        Err(SynthesisError::InvalidAudio)
                    }
                });
            self.record(result.as_ref().map(|_| ()).map_err(|error| *error));
            if let Ok(samples) = result {
                return Ok(samples);
            }
        }
        self.fallback_jobs.fetch_add(1, Ordering::SeqCst);
        Ok(self.clips.clip(announcement.kind()))
    }

    /// Disclosure theo provider chính: khi có AI voice, nhãn luôn hiển thị (kể cả lúc dùng clip).
    fn is_ai_voice(&self) -> bool {
        self.primary
            .as_ref()
            .is_some_and(|primary| primary.is_ai_voice())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::template::announce;
    use live_quiz_domain::{Count, RoundCounts, RoundResult};
    use std::sync::atomic::AtomicU32;
    type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

    /// Provider giả: thứ tự kết quả định sẵn, đếm số lần gọi.
    struct Scripted {
        results: Mutex<Vec<Result<Vec<i16>, SynthesisError>>>,
        delay: Duration,
        calls: AtomicU32,
    }
    impl SpeechSynthesizer for Scripted {
        fn synthesize(&self, _: &Announcement) -> Result<Vec<i16>, SynthesisError> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            std::thread::sleep(self.delay);
            let mut results = self.results.lock().unwrap_or_else(PoisonError::into_inner);
            if results.is_empty() {
                Ok(vec![7; 24])
            } else {
                results.remove(0)
            }
        }
        fn is_ai_voice(&self) -> bool {
            true
        }
    }

    fn no_winner() -> TestResult<Announcement> {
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

    fn setup(
        results: Vec<Result<Vec<i16>, SynthesisError>>,
        delay: Duration,
    ) -> (FallbackSynthesizer, Arc<Scripted>, Arc<AtomicU64>) {
        let primary = Arc::new(Scripted {
            results: Mutex::new(results),
            delay,
            calls: AtomicU32::new(0),
        });
        let clock = Arc::new(AtomicU64::new(0));
        let now = clock.clone();
        let policy = BreakerPolicy {
            failure_threshold: 2,
            cooldown: Duration::from_millis(1000),
            job_budget: Duration::from_millis(100),
        };
        let synth = FallbackSynthesizer::new(
            Some(primary.clone()),
            ClipLibrary::chimes(),
            policy,
            Arc::new(move || now.load(Ordering::SeqCst)),
        );
        (synth, primary, clock)
    }

    #[test]
    fn primary_audio_is_used_and_failures_fall_back_to_the_clip_for_the_kind() -> TestResult {
        let (synth, primary, _) = setup(
            vec![Ok(vec![1; 48]), Err(SynthesisError::Unavailable)],
            Duration::ZERO,
        );
        let announcement = no_winner()?;
        assert_eq!(synth.synthesize(&announcement)?, vec![1; 48]);
        let fallback = synth.synthesize(&announcement)?;
        assert_eq!(
            fallback,
            ClipLibrary::chimes().clip(AnnouncementKind::NoWinner)
        );
        assert_eq!(primary.calls.load(Ordering::SeqCst), 2);
        let health = synth.health();
        assert_eq!(
            (health.consecutive_failures, health.fallback_jobs_total),
            (1, 1)
        );
        assert_eq!(health.last_failure, Some(SynthesisError::Unavailable));
        assert!(synth.is_ai_voice());
        Ok(())
    }

    #[test]
    fn budget_timeout_uses_the_clip_without_waiting_for_the_slow_provider() -> TestResult {
        let (synth, _, _) = setup(Vec::new(), Duration::from_millis(500));
        let started = std::time::Instant::now();
        let audio = synth.synthesize(&no_winner()?)?;
        assert!(started.elapsed() < Duration::from_millis(400));
        assert_eq!(
            audio,
            ClipLibrary::chimes().clip(AnnouncementKind::NoWinner)
        );
        assert_eq!(synth.health().last_failure, Some(SynthesisError::Timeout));
        Ok(())
    }

    #[test]
    fn breaker_opens_after_threshold_half_opens_after_cooldown_and_recovers() -> TestResult {
        let failing = vec![Err(SynthesisError::Unavailable); 3];
        let (synth, primary, clock) = setup(failing, Duration::ZERO);
        let announcement = no_winner()?;
        synth.synthesize(&announcement)?;
        synth.synthesize(&announcement)?;
        assert_eq!(synth.health().breaker, BreakerState::Open);
        // Open: không gọi provider.
        synth.synthesize(&announcement)?;
        assert_eq!(primary.calls.load(Ordering::SeqCst), 2);
        // Hết cooldown: half-open thử một lần, lỗi → mở lại.
        clock.store(1000, Ordering::SeqCst);
        synth.synthesize(&announcement)?;
        assert_eq!(primary.calls.load(Ordering::SeqCst), 3);
        assert_eq!(synth.health().breaker, BreakerState::Open);
        // Lần thử sau thành công → đóng.
        clock.store(2000, Ordering::SeqCst);
        assert_eq!(synth.synthesize(&announcement)?, vec![7; 24]);
        assert_eq!(synth.health().breaker, BreakerState::Closed);
        assert_eq!(synth.health().consecutive_failures, 0);
        Ok(())
    }

    #[test]
    fn mute_reset_and_clip_only_mode() -> TestResult {
        let (synth, _, _) = setup(vec![Err(SynthesisError::Unavailable); 2], Duration::ZERO);
        let announcement = no_winner()?;
        synth.set_muted(true);
        assert_eq!(synth.synthesize(&announcement), Err(SynthesisError::Muted));
        synth.set_muted(false);
        synth.synthesize(&announcement)?;
        synth.synthesize(&announcement)?;
        assert_eq!(synth.health().breaker, BreakerState::Open);
        synth.reset();
        assert_eq!(synth.health().breaker, BreakerState::Closed);
        assert_eq!(synth.synthesize(&announcement)?, vec![7; 24]);

        let clips_only = FallbackSynthesizer::new(
            None,
            ClipLibrary::chimes(),
            BreakerPolicy::default(),
            Arc::new(|| 0),
        );
        assert!(!clips_only.is_ai_voice());
        assert_eq!(clips_only.synthesize(&announcement)?.len(), 7200);
        let winner = ClipLibrary::chimes().clip(AnnouncementKind::Winner);
        assert_eq!(winner.len(), 4320 + 6240);
        assert!(winner.iter().any(|sample| *sample != 0));
        Ok(())
    }

    #[test]
    fn clips_load_from_canonical_wav_files() -> TestResult {
        let golden =
            include_bytes!("../../../contracts/fixtures/scenarios/voice-playback/short.wav");
        let library = ClipLibrary::from_wavs(golden, golden)?;
        assert_eq!(library.clip(AnnouncementKind::Winner), vec![0; 240]);
        assert!(ClipLibrary::from_wavs(&[0; 4], golden).is_err());
        Ok(())
    }
}
