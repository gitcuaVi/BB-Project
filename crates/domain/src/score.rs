//! Điểm và số đếm: integer không âm, có giới hạn theo contract `count` (≤ i32::MAX).

use crate::error::{ValidationError, integer_in_range};
use serde::{Deserialize, Serialize};

/// Giới hạn contract `count`: an toàn cho mọi ngôn ngữ (PHP int, JS number, Rust i32).
pub const MAX_COUNT: u64 = 2_147_483_647;
pub const MIN_BASE_SCORE: u64 = 1;
pub const MAX_BASE_SCORE: u64 = 10_000;

macro_rules! bounded_count {
    ($(#[$meta:meta])* $name:ident, $field:literal) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(try_from = "i128", into = "u32")]
        pub struct $name(u32);

        impl $name {
            pub const ZERO: Self = Self(0);

            pub fn new(value: u32) -> Result<Self, ValidationError> {
                Self::try_from(i128::from(value))
            }

            pub fn get(self) -> u32 {
                self.0
            }

            /// Cộng có kiểm tra; `None` khi vượt `MAX_COUNT` thay vì overflow.
            pub fn checked_add(self, other: Self) -> Option<Self> {
                self.0.checked_add(other.0).and_then(|sum| Self::new(sum).ok())
            }
        }

        impl TryFrom<i128> for $name {
            type Error = ValidationError;

            fn try_from(value: i128) -> Result<Self, Self::Error> {
                let checked = integer_in_range($field, value, 0, MAX_COUNT)?;
                u32::try_from(checked)
                    .map(Self)
                    .map_err(|_| ValidationError::OutOfRange { field: $field, min: 0, max: MAX_COUNT, actual: value })
            }
        }

        impl From<$name> for u32 {
            fn from(value: $name) -> Self {
                value.0
            }
        }
    };
}

bounded_count!(
    /// Điểm tích lũy hoặc điểm một vòng. Không âm theo kiểu dữ liệu và không vượt `MAX_COUNT`.
    Score,
    "score"
);
bounded_count!(
    /// Số đếm (comment, người chơi, câu đúng).
    Count,
    "count"
);

/// Điểm gốc của một câu hỏi khi trả lời đúng: 1–10.000.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "i128", into = "u32")]
pub struct BaseScore(u32);

impl BaseScore {
    pub fn new(value: u32) -> Result<Self, ValidationError> {
        Self::try_from(i128::from(value))
    }

    pub fn as_score(self) -> Score {
        Score(self.0)
    }
}

impl TryFrom<i128> for BaseScore {
    type Error = ValidationError;

    fn try_from(value: i128) -> Result<Self, Self::Error> {
        let checked = integer_in_range("base_score", value, MIN_BASE_SCORE, MAX_BASE_SCORE)?;
        u32::try_from(checked)
            .map(Self)
            .map_err(|_| ValidationError::OutOfRange {
                field: "base_score",
                min: MIN_BASE_SCORE,
                max: MAX_BASE_SCORE,
                actual: value,
            })
    }
}

impl From<BaseScore> for u32 {
    fn from(value: BaseScore) -> Self {
        value.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_negative_score() {
        assert!(matches!(
            Score::try_from(-1_i128),
            Err(ValidationError::OutOfRange {
                field: "score",
                actual: -1,
                ..
            })
        ));
    }

    #[test]
    fn rejects_score_above_contract_limit() {
        assert!(Score::try_from(i128::from(MAX_COUNT) + 1).is_err());
    }

    #[test]
    fn checked_add_reports_overflow_instead_of_wrapping() -> Result<(), ValidationError> {
        let near_max = Score::new(2_147_483_600)?;
        assert_eq!(near_max.checked_add(Score::new(100)?), None);
        assert_eq!(
            Score::new(40)?.checked_add(Score::new(2)?),
            Some(Score::new(42)?)
        );
        Ok(())
    }

    #[test]
    fn rejects_zero_base_score() {
        assert!(BaseScore::new(0).is_err());
        assert!(BaseScore::new(10_001).is_err());
        assert!(BaseScore::new(10_000).is_ok());
    }
}
