//! Chấm đáp án và tính điểm một vòng. Pure, deterministic, chỉ dùng monotonic time do Engine cấp.
//! AI không tham gia chấm; mọi điểm tính bằng integer.

mod round_scoring;
mod rules;
mod window;

pub use round_scoring::{
    AnswerAssessment, AnswerOutcome, AnswerRejection, RoundScoring, RoundScoringContext,
    ScoreAward, ScoringError, score_round,
};
pub use rules::{AnswerPolicy, DEFAULT_MAX_SPEED_BONUS, MAX_SPEED_BONUS, ScoringRules};
pub use window::{AnswerWindow, WindowPosition};
