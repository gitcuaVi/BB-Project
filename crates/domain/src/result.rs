//! Kết quả một vòng theo contract `round_result`.

use crate::error::{ValidationError, check_text_length};
use crate::participant::Participant;
use crate::score::{Count, Score};
use crate::time::DurationMs;
use serde::{Deserialize, Serialize};

pub const MAX_RESULT_ANSWER_CHARS: usize = 120;
pub const MAX_RESULT_EXPLANATION_CHARS: usize = 300;

/// Người được ghi nhận trả lời đúng nhanh nhất.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "RoundWinnerRecord")]
pub struct RoundWinner {
    participant: Participant,
    /// Từ lúc mở nhận đáp án tới khi Engine nhận comment đúng (monotonic).
    response_time_ms: DurationMs,
    round_score: Score,
}

impl RoundWinner {
    /// Người thắng luôn có điểm vòng > 0.
    pub fn new(
        participant: Participant,
        response_time_ms: DurationMs,
        round_score: Score,
    ) -> Result<Self, ValidationError> {
        if round_score == Score::ZERO {
            return Err(ValidationError::Inconsistent {
                rule: "winner round_score must be positive",
            });
        }
        Ok(Self {
            participant,
            response_time_ms,
            round_score,
        })
    }

    pub fn participant(&self) -> &Participant {
        &self.participant
    }

    pub fn response_time(&self) -> DurationMs {
        self.response_time_ms
    }

    pub fn round_score(&self) -> Score {
        self.round_score
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RoundWinnerRecord {
    participant: Participant,
    response_time_ms: DurationMs,
    round_score: Score,
}

impl TryFrom<RoundWinnerRecord> for RoundWinner {
    type Error = ValidationError;

    fn try_from(record: RoundWinnerRecord) -> Result<Self, Self::Error> {
        Self::new(
            record.participant,
            record.response_time_ms,
            record.round_score,
        )
    }
}

/// Số liệu đã chấm của một vòng.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoundCounts {
    pub correct_users_count: Count,
    pub unique_participants_count: Count,
    pub accepted_comment_count: Count,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "RoundResultRecord")]
pub struct RoundResult {
    answer: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    explanation: Option<String>,
    winner: Option<RoundWinner>,
    correct_users_count: Count,
    unique_participants_count: Count,
    accepted_comment_count: Count,
}

impl RoundResult {
    /// Invariant: có winner ⇔ có người đúng; đúng ≤ người tham gia ≤ comment được nhận.
    pub fn new(
        answer: String,
        explanation: Option<String>,
        winner: Option<RoundWinner>,
        counts: RoundCounts,
    ) -> Result<Self, ValidationError> {
        check_text_length("answer", &answer, 1, MAX_RESULT_ANSWER_CHARS)?;
        if let Some(text) = &explanation {
            check_text_length("explanation", text, 1, MAX_RESULT_EXPLANATION_CHARS)?;
        }
        if winner.is_some() != (counts.correct_users_count > Count::ZERO) {
            return Err(ValidationError::Inconsistent {
                rule: "winner exists iff correct_users_count > 0",
            });
        }
        if counts.correct_users_count > counts.unique_participants_count {
            return Err(ValidationError::Inconsistent {
                rule: "correct_users_count <= unique_participants_count",
            });
        }
        if counts.unique_participants_count > counts.accepted_comment_count {
            return Err(ValidationError::Inconsistent {
                rule: "unique_participants_count <= accepted_comment_count",
            });
        }
        Ok(Self {
            answer,
            explanation,
            winner,
            correct_users_count: counts.correct_users_count,
            unique_participants_count: counts.unique_participants_count,
            accepted_comment_count: counts.accepted_comment_count,
        })
    }

    pub fn answer(&self) -> &str {
        &self.answer
    }

    pub fn explanation(&self) -> Option<&str> {
        self.explanation.as_deref()
    }

    pub fn winner(&self) -> Option<&RoundWinner> {
        self.winner.as_ref()
    }

    pub fn counts(&self) -> RoundCounts {
        RoundCounts {
            correct_users_count: self.correct_users_count,
            unique_participants_count: self.unique_participants_count,
            accepted_comment_count: self.accepted_comment_count,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RoundResultRecord {
    answer: String,
    #[serde(default)]
    explanation: Option<String>,
    winner: Option<RoundWinner>,
    correct_users_count: Count,
    unique_participants_count: Count,
    accepted_comment_count: Count,
}

impl TryFrom<RoundResultRecord> for RoundResult {
    type Error = ValidationError;

    fn try_from(record: RoundResultRecord) -> Result<Self, Self::Error> {
        Self::new(
            record.answer,
            record.explanation,
            record.winner,
            RoundCounts {
                correct_users_count: record.correct_users_count,
                unique_participants_count: record.unique_participants_count,
                accepted_comment_count: record.accepted_comment_count,
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::UserId;
    use crate::participant::{DisplayName, ParticipantKey, Platform};

    fn counts(correct: u32, unique: u32, accepted: u32) -> Result<RoundCounts, ValidationError> {
        Ok(RoundCounts {
            correct_users_count: Count::new(correct)?,
            unique_participants_count: Count::new(unique)?,
            accepted_comment_count: Count::new(accepted)?,
        })
    }

    fn winner() -> Result<RoundWinner, ValidationError> {
        let key = ParticipantKey {
            platform: Platform::Youtube,
            user_id: UserId::new("UC-user-kyn")?,
        };
        RoundWinner::new(
            Participant::new(key, DisplayName::new("Kyn")?, None),
            DurationMs::new(2_841)?,
            Score::new(135)?,
        )
    }

    #[test]
    fn rejects_winner_without_correct_users() -> Result<(), ValidationError> {
        let result = RoundResult::new(
            "LIGHTER".to_owned(),
            None,
            Some(winner()?),
            counts(0, 5, 5)?,
        );
        assert!(matches!(result, Err(ValidationError::Inconsistent { .. })));
        Ok(())
    }

    #[test]
    fn rejects_correct_users_without_winner() -> Result<(), ValidationError> {
        let result = RoundResult::new("LIGHTER".to_owned(), None, None, counts(3, 5, 5)?);
        assert!(matches!(result, Err(ValidationError::Inconsistent { .. })));
        Ok(())
    }

    #[test]
    fn rejects_more_correct_users_than_participants() -> Result<(), ValidationError> {
        let result = RoundResult::new(
            "LIGHTER".to_owned(),
            None,
            Some(winner()?),
            counts(6, 5, 9)?,
        );
        assert!(matches!(result, Err(ValidationError::Inconsistent { .. })));
        Ok(())
    }

    #[test]
    fn rejects_zero_score_winner() -> Result<(), ValidationError> {
        let key = ParticipantKey {
            platform: Platform::Youtube,
            user_id: UserId::new("u")?,
        };
        let participant = Participant::new(key, DisplayName::new("u")?, None);
        assert!(RoundWinner::new(participant, DurationMs::ZERO, Score::ZERO).is_err());
        Ok(())
    }

    #[test]
    fn accepts_round_without_winner() -> Result<(), ValidationError> {
        assert!(RoundResult::new("LIGHTER".to_owned(), None, None, counts(0, 12, 15)?).is_ok());
        Ok(())
    }
}
