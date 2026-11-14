//! Thời gian trong domain. Domain không đọc đồng hồ: Engine inject `MonotonicMs` từ monotonic clock.

use crate::error::{ValidationError, integer_in_range};
use serde::{Deserialize, Serialize};

/// Giới hạn contract `monotonic_ms` (số nguyên an toàn của JavaScript).
pub const MAX_MONOTONIC_MS: u64 = 9_007_199_254_740_991;
/// Giới hạn contract `duration_ms` (24 giờ).
pub const MAX_DURATION_MS: u64 = 86_400_000;
pub const MIN_QUESTION_DURATION_MS: u64 = 3_000;
pub const MAX_QUESTION_DURATION_MS: u64 = 120_000;

/// Mốc thời gian trên monotonic clock của Game Engine. Chỉ so sánh/trừ trong cùng một runtime.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "i128", into = "u64")]
pub struct MonotonicMs(u64);

impl MonotonicMs {
    pub fn new(value: u64) -> Result<Self, ValidationError> {
        Self::try_from(i128::from(value))
    }

    pub fn get(self) -> u64 {
        self.0
    }

    /// Mốc sau `duration`; `None` nếu vượt giới hạn contract.
    pub fn checked_add(self, duration: DurationMs) -> Option<Self> {
        self.0
            .checked_add(duration.get())
            .and_then(|value| Self::new(value).ok())
    }

    /// Khoảng từ `earlier` tới `self`; `None` nếu `earlier` nằm sau `self` hoặc quá 24 giờ.
    pub fn duration_since(self, earlier: Self) -> Option<DurationMs> {
        self.0
            .checked_sub(earlier.0)
            .and_then(|value| DurationMs::new(value).ok())
    }
}

impl TryFrom<i128> for MonotonicMs {
    type Error = ValidationError;

    fn try_from(value: i128) -> Result<Self, Self::Error> {
        integer_in_range("monotonic_ms", value, 0, MAX_MONOTONIC_MS).map(Self)
    }
}

impl From<MonotonicMs> for u64 {
    fn from(instant: MonotonicMs) -> Self {
        instant.0
    }
}

/// Khoảng thời gian (ms), không âm, tối đa 24 giờ.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "i128", into = "u64")]
pub struct DurationMs(u64);

impl DurationMs {
    pub const ZERO: Self = Self(0);

    pub fn new(value: u64) -> Result<Self, ValidationError> {
        Self::try_from(i128::from(value))
    }

    pub fn get(self) -> u64 {
        self.0
    }
}

impl TryFrom<i128> for DurationMs {
    type Error = ValidationError;

    fn try_from(value: i128) -> Result<Self, Self::Error> {
        integer_in_range("duration_ms", value, 0, MAX_DURATION_MS).map(Self)
    }
}

impl From<DurationMs> for u64 {
    fn from(duration: DurationMs) -> Self {
        duration.0
    }
}

/// Thời lượng nhận đáp án của một câu hỏi: 3–120 giây, nên không bao giờ bằng 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "i128", into = "u64")]
pub struct QuestionDuration(DurationMs);

impl QuestionDuration {
    pub fn from_millis(value: u64) -> Result<Self, ValidationError> {
        Self::try_from(i128::from(value))
    }

    pub fn as_duration(self) -> DurationMs {
        self.0
    }
}

impl TryFrom<i128> for QuestionDuration {
    type Error = ValidationError;

    fn try_from(value: i128) -> Result<Self, Self::Error> {
        let millis = integer_in_range(
            "duration_ms",
            value,
            MIN_QUESTION_DURATION_MS,
            MAX_QUESTION_DURATION_MS,
        )?;
        Ok(Self(DurationMs::new(millis)?))
    }
}

impl From<QuestionDuration> for u64 {
    fn from(duration: QuestionDuration) -> Self {
        duration.0.get()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_zero_question_duration() {
        assert!(matches!(
            QuestionDuration::from_millis(0),
            Err(ValidationError::OutOfRange {
                field: "duration_ms",
                actual: 0,
                ..
            })
        ));
    }

    #[test]
    fn accepts_question_duration_bounds_inclusive() {
        assert!(QuestionDuration::from_millis(MIN_QUESTION_DURATION_MS).is_ok());
        assert!(QuestionDuration::from_millis(MAX_QUESTION_DURATION_MS).is_ok());
        assert!(QuestionDuration::from_millis(MIN_QUESTION_DURATION_MS - 1).is_err());
        assert!(QuestionDuration::from_millis(MAX_QUESTION_DURATION_MS + 1).is_err());
    }

    #[test]
    fn rejects_negative_monotonic_value() {
        assert!(MonotonicMs::try_from(-1_i128).is_err());
    }

    #[test]
    fn measures_duration_between_monotonic_instants() -> Result<(), ValidationError> {
        let opened = MonotonicMs::new(5_000)?;
        let answered = MonotonicMs::new(7_841)?;
        assert_eq!(
            answered.duration_since(opened),
            Some(DurationMs::new(2_841)?)
        );
        assert_eq!(opened.duration_since(answered), None);
        Ok(())
    }

    #[test]
    fn checked_add_stays_within_contract_limit() -> Result<(), ValidationError> {
        let at_limit = MonotonicMs::new(MAX_MONOTONIC_MS)?;
        assert_eq!(at_limit.checked_add(DurationMs::new(1)?), None);
        Ok(())
    }
}
