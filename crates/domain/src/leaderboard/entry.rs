//! Một dòng leaderboard theo contract `leaderboard_entry`. Aggregate và tie-break thuộc 01.04.

use crate::error::{ValidationError, integer_in_range};
use crate::participant::Participant;
use crate::score::{Count, MAX_COUNT, Score};
use crate::time::{DurationMs, MAX_MONOTONIC_MS};
use serde::{Deserialize, Serialize};

/// Hạng bắt đầu từ 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "i128", into = "u32")]
pub struct Rank(u32);

impl Rank {
    pub const FIRST: Self = Self(1);

    pub fn new(value: u32) -> Result<Self, ValidationError> {
        Self::try_from(i128::from(value))
    }

    pub fn get(self) -> u32 {
        self.0
    }
}

impl TryFrom<i128> for Rank {
    type Error = ValidationError;

    fn try_from(value: i128) -> Result<Self, Self::Error> {
        let checked = integer_in_range("rank", value, 1, MAX_COUNT)?;
        u32::try_from(checked)
            .map(Self)
            .map_err(|_| ValidationError::OutOfRange {
                field: "rank",
                min: 1,
                max: MAX_COUNT,
                actual: value,
            })
    }
}

impl From<Rank> for u32 {
    fn from(rank: Rank) -> Self {
        rank.0
    }
}

/// Tổng thời gian trả lời đúng (ms) dùng cho tie-break; có thể vượt 24 giờ qua nhiều vòng.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(try_from = "i128", into = "u64")]
pub struct TotalResponseTimeMs(u64);

impl TotalResponseTimeMs {
    pub const ZERO: Self = Self(0);

    pub fn new(value: u64) -> Result<Self, ValidationError> {
        Self::try_from(i128::from(value))
    }

    pub fn get(self) -> u64 {
        self.0
    }
}

impl TryFrom<i128> for TotalResponseTimeMs {
    type Error = ValidationError;

    fn try_from(value: i128) -> Result<Self, Self::Error> {
        integer_in_range("total_correct_response_time_ms", value, 0, MAX_MONOTONIC_MS).map(Self)
    }
}

impl From<TotalResponseTimeMs> for u64 {
    fn from(value: TotalResponseTimeMs) -> Self {
        value.0
    }
}

/// Số liệu tích lũy của một người chơi.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ParticipantStanding {
    pub total_score: Score,
    pub correct_answers_count: Count,
    pub total_correct_response_time_ms: TotalResponseTimeMs,
}

impl ParticipantStanding {
    pub const EMPTY: Self = Self {
        total_score: Score::ZERO,
        correct_answers_count: Count::ZERO,
        total_correct_response_time_ms: TotalResponseTimeMs::ZERO,
    };

    /// Invariant: điểm và thời gian chỉ đến từ câu đúng, nên 0 câu đúng ⇒ 0 điểm và 0 ms.
    pub fn validate(self) -> Result<Self, ValidationError> {
        let has_no_correct_answers = self.correct_answers_count == Count::ZERO;
        let has_accumulated_values = self.total_score > Score::ZERO
            || self.total_correct_response_time_ms > TotalResponseTimeMs::ZERO;
        if has_no_correct_answers && has_accumulated_values {
            return Err(ValidationError::Inconsistent {
                rule: "score and response time require at least one correct answer",
            });
        }
        Ok(self)
    }

    /// Cộng thêm một câu đúng; `None` nếu bất kỳ tổng nào vượt giới hạn contract.
    pub fn with_correct_answer(
        self,
        round_score: Score,
        response_time: DurationMs,
    ) -> Option<Self> {
        let total_time = self
            .total_correct_response_time_ms
            .get()
            .checked_add(response_time.get())
            .and_then(|value| TotalResponseTimeMs::new(value).ok())?;
        Some(Self {
            total_score: self.total_score.checked_add(round_score)?,
            correct_answers_count: self
                .correct_answers_count
                .checked_add(Count::new(1).ok()?)?,
            total_correct_response_time_ms: total_time,
        })
    }

    pub fn has_scored(self) -> bool {
        self.correct_answers_count > Count::ZERO
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "LeaderboardEntryRecord")]
pub struct LeaderboardEntry {
    rank: Rank,
    #[serde(skip_serializing_if = "Option::is_none")]
    previous_rank: Option<Rank>,
    participant: Participant,
    total_score: Score,
    correct_answers_count: Count,
    total_correct_response_time_ms: TotalResponseTimeMs,
}

impl LeaderboardEntry {
    /// Invariant: điểm và thời gian chỉ đến từ câu đúng, nên 0 câu đúng ⇒ 0 điểm và 0 ms.
    pub fn new(
        rank: Rank,
        previous_rank: Option<Rank>,
        participant: Participant,
        standing: ParticipantStanding,
    ) -> Result<Self, ValidationError> {
        let standing = standing.validate()?;
        Ok(Self {
            rank,
            previous_rank,
            participant,
            total_score: standing.total_score,
            correct_answers_count: standing.correct_answers_count,
            total_correct_response_time_ms: standing.total_correct_response_time_ms,
        })
    }

    pub fn rank(&self) -> Rank {
        self.rank
    }

    pub fn previous_rank(&self) -> Option<Rank> {
        self.previous_rank
    }

    pub fn participant(&self) -> &Participant {
        &self.participant
    }

    pub fn standing(&self) -> ParticipantStanding {
        ParticipantStanding {
            total_score: self.total_score,
            correct_answers_count: self.correct_answers_count,
            total_correct_response_time_ms: self.total_correct_response_time_ms,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LeaderboardEntryRecord {
    rank: Rank,
    #[serde(default)]
    previous_rank: Option<Rank>,
    participant: Participant,
    total_score: Score,
    correct_answers_count: Count,
    total_correct_response_time_ms: TotalResponseTimeMs,
}

impl TryFrom<LeaderboardEntryRecord> for LeaderboardEntry {
    type Error = ValidationError;

    fn try_from(record: LeaderboardEntryRecord) -> Result<Self, Self::Error> {
        Self::new(
            record.rank,
            record.previous_rank,
            record.participant,
            ParticipantStanding {
                total_score: record.total_score,
                correct_answers_count: record.correct_answers_count,
                total_correct_response_time_ms: record.total_correct_response_time_ms,
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::UserId;
    use crate::participant::{DisplayName, ParticipantKey, Platform};

    fn participant() -> Result<Participant, ValidationError> {
        let key = ParticipantKey {
            platform: Platform::Youtube,
            user_id: UserId::new("UC-user-lan")?,
        };
        Ok(Participant::new(key, DisplayName::new("Lan")?, None))
    }

    #[test]
    fn rejects_rank_zero() {
        assert!(Rank::new(0).is_err());
        assert_eq!(Rank::new(1), Ok(Rank::FIRST));
    }

    #[test]
    fn rejects_score_without_correct_answers() -> Result<(), ValidationError> {
        let standing = ParticipantStanding {
            total_score: Score::new(100)?,
            correct_answers_count: Count::ZERO,
            total_correct_response_time_ms: TotalResponseTimeMs::ZERO,
        };
        assert!(LeaderboardEntry::new(Rank::FIRST, None, participant()?, standing).is_err());
        Ok(())
    }

    #[test]
    fn accepts_participant_with_no_points_yet() -> Result<(), ValidationError> {
        let standing = ParticipantStanding {
            total_score: Score::ZERO,
            correct_answers_count: Count::ZERO,
            total_correct_response_time_ms: TotalResponseTimeMs::ZERO,
        };
        assert!(
            LeaderboardEntry::new(Rank::new(7)?, Some(Rank::new(5)?), participant()?, standing)
                .is_ok()
        );
        Ok(())
    }
}
