use crate::error::ValidationError;
use crate::time::{DurationMs, MonotonicMs, QuestionDuration};

/// Cửa sổ nhận đáp án trên monotonic clock của Engine, **gồm cả hai đầu**:
/// `accept_from <= local_received_at <= accept_until`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AnswerWindow {
    accept_from: MonotonicMs,
    accept_until: MonotonicMs,
}

/// Vị trí của một thời điểm so với cửa sổ.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowPosition {
    BeforeOpen,
    Inside,
    AfterClose,
}

impl AnswerWindow {
    /// Cửa sổ phải dài hơn 0 ms để speed bonus có mẫu số khác 0.
    pub fn new(
        accept_from: MonotonicMs,
        accept_until: MonotonicMs,
    ) -> Result<Self, ValidationError> {
        if accept_until <= accept_from {
            return Err(ValidationError::Inconsistent {
                rule: "accept_until must be after accept_from",
            });
        }
        Ok(Self {
            accept_from,
            accept_until,
        })
    }

    /// Mở tại `accept_from` và đóng sau đúng thời lượng câu hỏi.
    pub fn opening_at(
        accept_from: MonotonicMs,
        duration: QuestionDuration,
    ) -> Result<Self, ValidationError> {
        let accept_until =
            accept_from
                .checked_add(duration.as_duration())
                .ok_or(ValidationError::OutOfRange {
                    field: "accept_until",
                    min: 0,
                    max: crate::time::MAX_MONOTONIC_MS,
                    actual: i128::from(accept_from.get())
                        + i128::from(duration.as_duration().get()),
                })?;
        Self::new(accept_from, accept_until)
    }

    pub fn accept_from(self) -> MonotonicMs {
        self.accept_from
    }

    pub fn accept_until(self) -> MonotonicMs {
        self.accept_until
    }

    pub fn position_of(self, received_at: MonotonicMs) -> WindowPosition {
        if received_at < self.accept_from {
            WindowPosition::BeforeOpen
        } else if received_at > self.accept_until {
            WindowPosition::AfterClose
        } else {
            WindowPosition::Inside
        }
    }

    /// Tổng độ dài cửa sổ (ms), luôn > 0.
    pub fn length_ms(self) -> u64 {
        self.accept_until.get() - self.accept_from.get()
    }

    /// Thời gian từ lúc mở tới `received_at`; `None` nếu ngoài cửa sổ.
    pub fn response_time(self, received_at: MonotonicMs) -> Option<DurationMs> {
        match self.position_of(received_at) {
            WindowPosition::Inside => received_at.duration_since(self.accept_from),
            WindowPosition::BeforeOpen | WindowPosition::AfterClose => None,
        }
    }

    /// Thời gian còn lại tới lúc đóng (ms); `None` nếu ngoài cửa sổ.
    pub fn remaining_ms(self, received_at: MonotonicMs) -> Option<u64> {
        match self.position_of(received_at) {
            WindowPosition::Inside => Some(self.accept_until.get() - received_at.get()),
            WindowPosition::BeforeOpen | WindowPosition::AfterClose => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(value: u64) -> Result<MonotonicMs, ValidationError> {
        MonotonicMs::new(value)
    }

    #[test]
    fn both_boundaries_are_inclusive() -> Result<(), ValidationError> {
        let window = AnswerWindow::new(at(10_000)?, at(20_000)?)?;
        assert_eq!(window.position_of(at(9_999)?), WindowPosition::BeforeOpen);
        assert_eq!(window.position_of(at(10_000)?), WindowPosition::Inside);
        assert_eq!(window.position_of(at(20_000)?), WindowPosition::Inside);
        assert_eq!(window.position_of(at(20_001)?), WindowPosition::AfterClose);
        Ok(())
    }

    #[test]
    fn rejects_empty_or_reversed_window() -> Result<(), ValidationError> {
        assert!(AnswerWindow::new(at(5)?, at(5)?).is_err());
        assert!(AnswerWindow::new(at(6)?, at(5)?).is_err());
        Ok(())
    }

    #[test]
    fn opening_at_uses_question_duration() -> Result<(), ValidationError> {
        let window = AnswerWindow::opening_at(at(1_000)?, QuestionDuration::from_millis(10_000)?)?;
        assert_eq!(window.accept_until(), at(11_000)?);
        assert_eq!(window.length_ms(), 10_000);
        Ok(())
    }

    #[test]
    fn measures_response_and_remaining_time_only_inside() -> Result<(), ValidationError> {
        let window = AnswerWindow::new(at(1_000)?, at(11_000)?)?;
        assert_eq!(
            window.response_time(at(3_000)?),
            Some(DurationMs::new(2_000)?)
        );
        assert_eq!(window.remaining_ms(at(3_000)?), Some(8_000));
        assert_eq!(window.remaining_ms(at(11_000)?), Some(0));
        assert_eq!(window.response_time(at(11_001)?), None);
        Ok(())
    }
}
