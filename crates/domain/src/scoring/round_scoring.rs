use super::rules::{AnswerPolicy, ScoringRules};
use super::window::{AnswerWindow, WindowPosition};
use crate::answer::AnswerEvent;
use crate::error::ValidationError;
use crate::ids::{EventId, RoundId};
use crate::normalization::{
    AnswerKeyMismatch, AnswerNormalizer, NormalizationRejection, NormalizedAnswer, Normalizer,
};
use crate::participant::{Participant, ParticipantKey, Platform};
use crate::question::Question;
use crate::result::{RoundCounts, RoundResult, RoundWinner};
use crate::score::{Count, Score};
use crate::time::{DurationMs, MonotonicMs};
use std::collections::HashSet;
use std::fmt;

/// Lý do một comment không được điểm. `code()` là reason code ổn định cho log/thống kê.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AnswerRejection {
    /// Là một lần trả lời hợp lệ nhưng sai đáp án.
    WrongAnswer,
    /// Không chuẩn hóa được thành đáp án (ví dụ "haha" ở câu multiple choice); không mất lượt.
    NotAnAnswer(NormalizationRejection),
    /// Người này đã có một lần trả lời được chấm trong vòng (first-answer policy).
    AlreadyAnswered,
    BeforeWindow,
    AfterWindow,
    /// Comment thuộc vòng khác.
    OtherRound,
    /// Cùng `(platform, event_id)` đã được xử lý.
    DuplicateEvent,
}

impl AnswerRejection {
    pub fn code(self) -> &'static str {
        match self {
            Self::WrongAnswer => "wrong_answer",
            Self::NotAnAnswer(NormalizationRejection::InputTooLong) => "input_too_long",
            Self::NotAnAnswer(NormalizationRejection::EmptyAfterTrim) => "empty_answer",
            Self::NotAnAnswer(NormalizationRejection::InvalidFormat) => "invalid_answer_format",
            Self::AlreadyAnswered => "already_answered",
            Self::BeforeWindow => "before_answer_window",
            Self::AfterWindow => "after_answer_window",
            Self::OtherRound => "other_round",
            Self::DuplicateEvent => "duplicate_event",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnswerOutcome {
    Correct {
        round_score: Score,
        response_time: DurationMs,
    },
    Rejected(AnswerRejection),
}

/// Kết quả chấm của một comment, theo thứ tự chấm.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnswerAssessment {
    pub event_id: EventId,
    pub participant: ParticipantKey,
    pub outcome: AnswerOutcome,
}

/// Điểm một người nhận trong vòng; input cho leaderboard (01.04).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScoreAward {
    pub participant: Participant,
    pub event_id: EventId,
    pub received_at: MonotonicMs,
    pub response_time: DurationMs,
    pub round_score: Score,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoundScoring {
    /// Mọi comment đầu vào, theo thứ tự chấm `(received_at, platform, event_id, ...)`.
    pub assessments: Vec<AnswerAssessment>,
    /// Tối đa một award mỗi người, người nhanh nhất đứng đầu.
    pub awards: Vec<ScoreAward>,
    pub result: RoundResult,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScoringError {
    /// Đáp án trong game pack không chuẩn hóa được: lỗi dữ liệu, phải chặn trước khi chạy vòng.
    InvalidAnswerKey(AnswerKeyMismatch),
    InvalidResult(ValidationError),
}

impl fmt::Display for ScoringError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidAnswerKey(mismatch) => write!(formatter, "cannot score round: {mismatch}"),
            Self::InvalidResult(error) => write!(formatter, "cannot build round result: {error}"),
        }
    }
}

impl std::error::Error for ScoringError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::InvalidAnswerKey(mismatch) => Some(mismatch),
            Self::InvalidResult(error) => Some(error),
        }
    }
}

/// Bối cảnh đã khóa của một vòng.
#[derive(Debug, Clone, Copy)]
pub struct RoundScoringContext<'a> {
    pub round_id: &'a RoundId,
    pub question: &'a Question,
    pub window: AnswerWindow,
    pub rules: ScoringRules,
}

/// Chấm toàn bộ comment của một vòng. Pure và deterministic: thứ tự input không ảnh hưởng kết quả,
/// gửi lặp cùng event không đổi kết quả, nên replay event log tạo cùng `RoundScoring`.
pub fn score_round(
    context: RoundScoringContext<'_>,
    answers: &[AnswerEvent],
) -> Result<RoundScoring, ScoringError> {
    let question = context.question;
    let normalizer =
        Normalizer::for_question(question.question_type(), context.rules.number_locale());
    let expected = normalizer
        .normalize_answer_key(question.question_type(), question.answer_key())
        .map_err(ScoringError::InvalidAnswerKey)?;

    let mut ordered: Vec<&AnswerEvent> = answers.iter().collect();
    ordered.sort_by(|left, right| scoring_order_key(left).cmp(&scoring_order_key(right)));

    let mut tally = RoundTally::default();
    let assessments = ordered
        .into_iter()
        .map(|answer| tally.assess(&context, &normalizer, &expected, answer))
        .collect();

    let result = tally
        .build_result(question)
        .map_err(ScoringError::InvalidResult)?;
    Ok(RoundScoring {
        assessments,
        awards: tally.awards,
        result,
    })
}

/// Khóa sắp xếp toàn phần: thời điểm nhận, rồi `(platform, event_id)` như kế hoạch tổng mục 8.4;
/// các field sau chỉ để event trùng ID vẫn có thứ tự xác định.
fn scoring_order_key(answer: &AnswerEvent) -> (MonotonicMs, Platform, &str, &str, &str) {
    let participant = answer.participant();
    (
        answer.received_at(),
        participant.key().platform,
        answer.event_id().as_str(),
        answer.text().as_str(),
        answer.round_id().as_str(),
    )
}

#[derive(Default)]
struct RoundTally {
    seen_events: HashSet<(Platform, EventId)>,
    participants_in_window: HashSet<ParticipantKey>,
    participants_answered: HashSet<ParticipantKey>,
    accepted_comment_count: usize,
    correct_users_count: usize,
    awards: Vec<ScoreAward>,
}

impl RoundTally {
    fn assess(
        &mut self,
        context: &RoundScoringContext<'_>,
        normalizer: &Normalizer,
        expected: &NormalizedAnswer,
        answer: &AnswerEvent,
    ) -> AnswerAssessment {
        let participant = answer.participant().key();
        let outcome = self.outcome_of(context, normalizer, expected, answer, &participant);
        AnswerAssessment {
            event_id: answer.event_id().clone(),
            participant,
            outcome,
        }
    }

    fn outcome_of(
        &mut self,
        context: &RoundScoringContext<'_>,
        normalizer: &Normalizer,
        expected: &NormalizedAnswer,
        answer: &AnswerEvent,
        participant: &ParticipantKey,
    ) -> AnswerOutcome {
        use AnswerRejection as Reject;
        if !self
            .seen_events
            .insert((participant.platform, answer.event_id().clone()))
        {
            return AnswerOutcome::Rejected(Reject::DuplicateEvent);
        }
        if answer.round_id() != context.round_id {
            return AnswerOutcome::Rejected(Reject::OtherRound);
        }
        match context.window.position_of(answer.received_at()) {
            WindowPosition::BeforeOpen => return AnswerOutcome::Rejected(Reject::BeforeWindow),
            WindowPosition::AfterClose => return AnswerOutcome::Rejected(Reject::AfterWindow),
            WindowPosition::Inside => {}
        }
        self.accepted_comment_count += 1;
        self.participants_in_window.insert(participant.clone());

        match context.rules.answer_policy() {
            AnswerPolicy::FirstAnswerOnly if self.participants_answered.contains(participant) => {
                return AnswerOutcome::Rejected(Reject::AlreadyAnswered);
            }
            AnswerPolicy::FirstAnswerOnly => {}
        }
        let normalized = match normalizer.normalize(answer.text().as_str()) {
            Ok(normalized) => normalized,
            Err(rejection) => return AnswerOutcome::Rejected(Reject::NotAnAnswer(rejection)),
        };
        self.participants_answered.insert(participant.clone());
        if normalized != *expected {
            return AnswerOutcome::Rejected(Reject::WrongAnswer);
        }
        self.award(context, answer)
    }

    fn award(&mut self, context: &RoundScoringContext<'_>, answer: &AnswerEvent) -> AnswerOutcome {
        let received_at = answer.received_at();
        let scored = context
            .rules
            .score_correct_answer(context.question.base_score(), context.window, received_at)
            .zip(context.window.response_time(received_at));
        let Some((round_score, response_time)) = scored else {
            // Không xảy ra: received_at đã được kiểm tra nằm trong cửa sổ ở bước trước.
            return AnswerOutcome::Rejected(AnswerRejection::AfterWindow);
        };
        self.correct_users_count += 1;
        self.awards.push(ScoreAward {
            participant: answer.participant().clone(),
            event_id: answer.event_id().clone(),
            received_at,
            response_time,
            round_score,
        });
        AnswerOutcome::Correct {
            round_score,
            response_time,
        }
    }

    fn build_result(&self, question: &Question) -> Result<RoundResult, ValidationError> {
        let winner = self
            .awards
            .first()
            .map(|award| {
                RoundWinner::new(
                    award.participant.clone(),
                    award.response_time,
                    award.round_score,
                )
            })
            .transpose()?;
        RoundResult::new(
            question.answer_key().as_contract_str().to_owned(),
            question.explanation().map(str::to_owned),
            winner,
            RoundCounts {
                correct_users_count: to_count(self.correct_users_count)?,
                unique_participants_count: to_count(self.participants_in_window.len())?,
                accepted_comment_count: to_count(self.accepted_comment_count)?,
            },
        )
    }
}

fn to_count(value: usize) -> Result<Count, ValidationError> {
    let too_large = || ValidationError::OutOfRange {
        field: "count",
        min: 0,
        max: crate::score::MAX_COUNT,
        actual: i128::try_from(value).unwrap_or(i128::MAX),
    };
    u32::try_from(value)
        .map_err(|_| too_large())
        .and_then(Count::new)
}
