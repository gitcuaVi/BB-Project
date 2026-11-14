use super::entry::LeaderboardEntry;
use crate::error::ValidationError;
use crate::score::Count;
use serde::{Deserialize, Serialize};

/// Giới hạn contract `leaderboard.entries`.
pub const MAX_LEADERBOARD_ENTRIES: usize = 50;

/// Top N đã sắp theo tie-break của domain, theo contract `leaderboard`. Client không sắp lại.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "LeaderboardViewRecord")]
pub struct LeaderboardView {
    entries: Vec<LeaderboardEntry>,
    ranked_participants_count: Count,
}

impl LeaderboardView {
    /// Invariant: ≤ 50 dòng, hạng tăng chặt, không nhiều dòng hơn số người được xếp hạng.
    pub fn new(
        entries: Vec<LeaderboardEntry>,
        ranked_participants_count: Count,
    ) -> Result<Self, ValidationError> {
        if entries.len() > MAX_LEADERBOARD_ENTRIES {
            return Err(ValidationError::TooLong {
                field: "leaderboard.entries",
                max_chars: MAX_LEADERBOARD_ENTRIES,
            });
        }
        if entries
            .windows(2)
            .any(|pair| pair[0].rank() >= pair[1].rank())
        {
            return Err(ValidationError::Inconsistent {
                rule: "leaderboard ranks must strictly increase",
            });
        }
        if u64::try_from(entries.len()).unwrap_or(u64::MAX)
            > u64::from(ranked_participants_count.get())
        {
            return Err(ValidationError::Inconsistent {
                rule: "entries exceed ranked_participants_count",
            });
        }
        Ok(Self {
            entries,
            ranked_participants_count,
        })
    }

    pub fn entries(&self) -> &[LeaderboardEntry] {
        &self.entries
    }

    pub fn ranked_participants_count(&self) -> Count {
        self.ranked_participants_count
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LeaderboardViewRecord {
    entries: Vec<LeaderboardEntry>,
    ranked_participants_count: Count,
}

impl TryFrom<LeaderboardViewRecord> for LeaderboardView {
    type Error = ValidationError;

    fn try_from(record: LeaderboardViewRecord) -> Result<Self, Self::Error> {
        Self::new(record.entries, record.ranked_participants_count)
    }
}
