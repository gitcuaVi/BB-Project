//! State của vòng chơi theo contract `round_state`. Owner của transition là crates/game-engine.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoundState {
    /// Chưa có vòng nào đang chạy trong session.
    Idle,
    Preparing,
    Countdown,
    AcceptingAnswers,
    Scoring,
    Announcing,
    ShowingResult,
}

impl RoundState {
    /// Chỉ state này nhận đáp án; mọi state khác loại đáp án.
    pub fn is_accepting_answers(self) -> bool {
        self == Self::AcceptingAnswers
    }

    /// Kết quả (và đáp án) chỉ được công khai từ ANNOUNCING trở đi.
    pub fn can_reveal_result(self) -> bool {
        matches!(self, Self::Announcing | Self::ShowingResult)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_accepting_answers_accepts_answers() {
        let states = [
            RoundState::Idle,
            RoundState::Preparing,
            RoundState::Countdown,
            RoundState::AcceptingAnswers,
            RoundState::Scoring,
            RoundState::Announcing,
            RoundState::ShowingResult,
        ];
        let accepting: Vec<_> = states
            .into_iter()
            .filter(|state| state.is_accepting_answers())
            .collect();
        assert_eq!(accepting, vec![RoundState::AcceptingAnswers]);
    }

    #[test]
    fn result_is_hidden_before_announcing() {
        assert!(!RoundState::Scoring.can_reveal_result());
        assert!(RoundState::Announcing.can_reveal_result());
        assert!(RoundState::ShowingResult.can_reveal_result());
    }
}
