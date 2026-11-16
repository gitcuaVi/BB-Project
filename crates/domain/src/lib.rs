//! Domain thuần của Live Quiz Studio: entities, value objects và (các work package sau)
//! chuẩn hóa đáp án, chấm điểm, leaderboard.
//!
//! Ràng buộc module: không I/O, không đọc wall clock, không phụ thuộc database/HTTP/nền tảng/AI.
//! Mọi type kiểm tra invariant ngay khi tạo, kể cả khi deserialize từ contract v1.

pub mod answer;
pub mod error;
pub mod ids;
pub mod leaderboard;
pub mod normalization;
pub mod participant;
pub mod question;
pub mod recovery;
pub mod repository;
pub mod result;
pub mod round;
pub mod score;
pub mod scoring;
pub mod time;

pub use answer::{AnswerEvent, AnswerText};
pub use error::ValidationError;
pub use ids::{AssetId, EventId, QuestionId, RoundId, SessionId, UserId};
pub use leaderboard::{
    Leaderboard, LeaderboardEntry, LeaderboardView, ParticipantStanding, Rank, TotalResponseTimeMs,
};
pub use normalization::{
    AnswerNormalizer, NormalizationRejection, NormalizedAnswer, Normalizer, NumberLocale,
};
pub use participant::{AvatarUrl, DisplayName, Participant, ParticipantKey, Platform};
pub use question::{
    AnswerKey, Choice, ChoiceKey, Difficulty, Question, QuestionRecord, QuestionType,
};
pub use result::{RoundCounts, RoundResult, RoundWinner};
pub use round::RoundState;
pub use score::{BaseScore, Count, Score};
pub use time::{DurationMs, MonotonicMs, QuestionDuration};
