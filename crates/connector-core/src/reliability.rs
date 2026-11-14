//! Hợp đồng reconnect/backoff và checkpoint cursor. Pure: không ngủ, không đọc đồng hồ, không
//! random; adapter cung cấp mẫu jitter và tự chờ `delay_ms`.

use crate::connector::ResumeCursor;
use crate::content::ConnectorHealth;
use crate::error::ConnectorError;
use live_quiz_domain::ValidationError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BackoffPolicy {
    initial_delay_ms: u64,
    max_delay_ms: u64,
    multiplier: u64,
    /// Phần trăm tối đa giảm ngẫu nhiên khỏi delay để nhiều client không reconnect cùng lúc.
    jitter_percent: u64,
}

impl BackoffPolicy {
    pub fn new(
        initial_delay_ms: u64,
        max_delay_ms: u64,
        multiplier: u64,
        jitter_percent: u64,
    ) -> Result<Self, ValidationError> {
        if initial_delay_ms == 0
            || max_delay_ms < initial_delay_ms
            || multiplier < 2
            || jitter_percent > 100
        {
            return Err(ValidationError::Inconsistent {
                rule: "backoff needs 0 < initial <= max, multiplier >= 2, jitter <= 100%",
            });
        }
        Ok(Self {
            initial_delay_ms,
            max_delay_ms,
            multiplier,
            jitter_percent,
        })
    }

    /// Delay cho lần thử thứ `attempt` (0 = lần đầu): `min(initial × multiplier^attempt, max)` trừ
    /// jitter tỉ lệ với `jitter_sample` (adapter truyền số ngẫu nhiên; test truyền số cố định).
    pub fn delay_ms(self, attempt: u32, jitter_sample: u64) -> u64 {
        let factor = self.multiplier.checked_pow(attempt).unwrap_or(u64::MAX);
        let base = self
            .initial_delay_ms
            .saturating_mul(factor)
            .min(self.max_delay_ms);
        let max_jitter = base / 100 * self.jitter_percent + base % 100 * self.jitter_percent / 100;
        let jitter = if max_jitter == 0 {
            0
        } else {
            jitter_sample % (max_jitter + 1)
        };
        base - jitter
    }
}

impl Default for BackoffPolicy {
    /// 0,5 giây → tối đa 30 giây, nhân đôi mỗi lần, jitter 20%.
    fn default() -> Self {
        Self {
            initial_delay_ms: 500,
            max_delay_ms: 30_000,
            multiplier: 2,
            jitter_percent: 20,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReconnectDecision {
    /// Chờ rồi `connect` lại với cursor đã commit.
    RetryAfter { delay_ms: u64, attempt: u32 },
    /// Không tự reconnect: cần người dùng (đăng nhập lại) hoặc live đã kết thúc.
    Stop { health: ConnectorHealth },
}

/// Theo dõi health và quyết định reconnect. Một instance cho mỗi connector đang chạy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReconnectSupervisor {
    policy: BackoffPolicy,
    consecutive_failures: u32,
    health: ConnectorHealth,
}

impl ReconnectSupervisor {
    pub fn new(policy: BackoffPolicy) -> Self {
        Self {
            policy,
            consecutive_failures: 0,
            health: ConnectorHealth::Disconnected,
        }
    }

    pub fn health(&self) -> ConnectorHealth {
        self.health
    }

    pub fn consecutive_failures(&self) -> u32 {
        self.consecutive_failures
    }

    pub fn on_connected(&mut self) {
        self.consecutive_failures = 0;
        self.health = ConnectorHealth::Connected;
    }

    /// Kết nối vẫn sống nhưng có vấn đề (ví dụ quota sắp hết).
    pub fn on_degraded(&mut self) {
        self.health = ConnectorHealth::Degraded;
    }

    pub fn on_failure(&mut self, error: &ConnectorError, jitter_sample: u64) -> ReconnectDecision {
        if !error.code.is_retryable() {
            self.health = error.code.health_on_failure();
            return ReconnectDecision::Stop {
                health: self.health,
            };
        }
        let attempt = self.consecutive_failures;
        self.consecutive_failures = self.consecutive_failures.saturating_add(1);
        self.health = ConnectorHealth::Reconnecting;
        let backoff = self.policy.delay_ms(attempt, jitter_sample);
        let delay_ms = error
            .retry_after_ms
            .map_or(backoff, |hint| hint.max(backoff));
        ReconnectDecision::RetryAfter { delay_ms, attempt }
    }

    pub fn on_disconnected(&mut self) {
        self.health = ConnectorHealth::Disconnected;
    }
}

/// Cursor chỉ được commit sau khi mọi event của lô đã được Engine nhận bền vững. Crash giữa
/// `stage` và `commit` → resume từ cursor cũ → nhận lại lô (at-least-once) → Engine dedup.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CursorCheckpoint {
    committed: Option<ResumeCursor>,
    staged: Option<ResumeCursor>,
}

impl CursorCheckpoint {
    /// Khôi phục từ cursor đã persist.
    pub fn restored(committed: Option<ResumeCursor>) -> Self {
        Self {
            committed,
            staged: None,
        }
    }

    /// Ghi nhận cursor của lô vừa nhận; chưa dùng để resume.
    pub fn stage(&mut self, cursor: Option<ResumeCursor>) {
        if cursor.is_some() {
            self.staged = cursor;
        }
    }

    /// Engine đã nhận bền vững lô đã stage. Trả cursor cần persist, nếu có thay đổi.
    pub fn commit(&mut self) -> Option<&ResumeCursor> {
        let staged = self.staged.take()?;
        self.committed = Some(staged);
        self.committed.as_ref()
    }

    /// Lô đã stage không được giao (lỗi trước khi Engine nhận): bỏ cursor đó.
    pub fn discard_staged(&mut self) {
        self.staged = None;
    }

    pub fn resume_point(&self) -> Option<&ResumeCursor> {
        self.committed.as_ref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::ConnectorErrorCode;

    #[test]
    fn backoff_grows_exponentially_and_is_capped() {
        let policy = BackoffPolicy::default();
        let delays: Vec<u64> = (0..10).map(|attempt| policy.delay_ms(attempt, 0)).collect();
        assert_eq!(
            delays,
            [
                500, 1_000, 2_000, 4_000, 8_000, 16_000, 30_000, 30_000, 30_000, 30_000
            ]
        );
        assert_eq!(policy.delay_ms(u32::MAX, 0), 30_000);
    }

    #[test]
    fn jitter_only_shortens_delay_within_percent() {
        let policy = BackoffPolicy::default();
        for sample in [0, 1, 99, 100, 5_000, u64::MAX] {
            let delay = policy.delay_ms(3, sample);
            assert!(
                (3_200..=4_000).contains(&delay),
                "sample {sample} → {delay}"
            );
        }
    }

    #[test]
    fn rejects_invalid_policies() {
        assert!(BackoffPolicy::new(0, 10, 2, 0).is_err());
        assert!(BackoffPolicy::new(10, 5, 2, 0).is_err());
        assert!(BackoffPolicy::new(10, 50, 1, 0).is_err());
        assert!(BackoffPolicy::new(10, 50, 2, 101).is_err());
    }

    #[test]
    fn supervisor_retries_transient_errors_and_resets_on_connect() {
        let mut supervisor = ReconnectSupervisor::new(BackoffPolicy::default());
        let network = ConnectorError::new(ConnectorErrorCode::NetworkUnavailable);
        assert_eq!(
            supervisor.on_failure(&network, 0),
            ReconnectDecision::RetryAfter {
                delay_ms: 500,
                attempt: 0
            }
        );
        assert_eq!(
            supervisor.on_failure(&network, 0),
            ReconnectDecision::RetryAfter {
                delay_ms: 1_000,
                attempt: 1
            }
        );
        assert_eq!(supervisor.health(), ConnectorHealth::Reconnecting);
        supervisor.on_connected();
        assert_eq!(supervisor.health(), ConnectorHealth::Connected);
        assert_eq!(
            supervisor.on_failure(&network, 0),
            ReconnectDecision::RetryAfter {
                delay_ms: 500,
                attempt: 0
            }
        );
    }

    #[test]
    fn supervisor_honours_platform_retry_after() {
        let mut supervisor = ReconnectSupervisor::new(BackoffPolicy::default());
        let quota = ConnectorError::new(ConnectorErrorCode::QuotaExceeded).with_retry_after(60_000);
        assert_eq!(
            supervisor.on_failure(&quota, 0),
            ReconnectDecision::RetryAfter {
                delay_ms: 60_000,
                attempt: 0
            }
        );
    }

    #[test]
    fn supervisor_stops_on_credential_or_ended_live() {
        let mut supervisor = ReconnectSupervisor::new(BackoffPolicy::default());
        let decision =
            supervisor.on_failure(&ConnectorError::new(ConnectorErrorCode::Unauthorized), 0);
        assert_eq!(
            decision,
            ReconnectDecision::Stop {
                health: ConnectorHealth::Unauthorized
            }
        );
        let decision =
            supervisor.on_failure(&ConnectorError::new(ConnectorErrorCode::LiveEnded), 0);
        assert_eq!(
            decision,
            ReconnectDecision::Stop {
                health: ConnectorHealth::Disconnected
            }
        );
    }

    #[test]
    fn checkpoint_resumes_from_last_committed_cursor_only() -> Result<(), ValidationError> {
        let mut checkpoint = CursorCheckpoint::default();
        checkpoint.stage(Some(ResumeCursor::new("page-1")?));
        assert_eq!(
            checkpoint.resume_point(),
            None,
            "staged cursor must not be used before commit"
        );
        assert_eq!(
            checkpoint.commit().map(ResumeCursor::as_str),
            Some("page-1")
        );
        checkpoint.stage(Some(ResumeCursor::new("page-2")?));
        checkpoint.discard_staged();
        assert_eq!(
            checkpoint.resume_point().map(ResumeCursor::as_str),
            Some("page-1")
        );
        checkpoint.stage(None);
        assert_eq!(checkpoint.commit(), None);
        Ok(())
    }
}
