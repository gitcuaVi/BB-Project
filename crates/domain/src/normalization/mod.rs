//! Chuẩn hóa đáp án trước khi so khớp. Chỉ áp dụng phép biến đổi đã khóa trong rule game:
//! không sửa chính tả, không bỏ từ/dấu câu/emoji, không gộp khoảng trắng giữa, không dùng AI.
//!
//! Cả đáp án (`AnswerKey`) và comment đi qua cùng một normalizer, rồi so sánh bằng `==`.

mod exact_number;
mod exact_word;
mod multiple_choice;

pub use exact_number::{ExactNumberNormalizer, NumberLocale};
pub use exact_word::ExactWordNormalizer;
pub use multiple_choice::MultipleChoiceNormalizer;

use crate::answer::MAX_ANSWER_TEXT_CHARS;
use crate::question::{AnswerKey, QuestionType};
use std::fmt;

/// Giới hạn kiểm tra trước mọi xử lý, tính bằng byte (O(1)): 500 code point × 4 byte UTF-8.
pub const MAX_NORMALIZATION_INPUT_BYTES: usize = MAX_ANSWER_TEXT_CHARS * 4;

/// Giá trị đã chuẩn hóa; hai đáp án khớp khi và chỉ khi bằng nhau.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct NormalizedAnswer(String);

impl NormalizedAnswer {
    pub(crate) fn new(value: String) -> Self {
        Self(value)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Lý do một comment không thể là đáp án cho loại câu hỏi này. Comment bị loại vẫn là
/// "đáp án sai", không phải lỗi hệ thống; reason dùng cho thống kê và 01.03.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NormalizationRejection {
    InputTooLong,
    EmptyAfterTrim,
    InvalidFormat,
}

impl fmt::Display for NormalizationRejection {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::InputTooLong => "input_too_long",
            Self::EmptyAfterTrim => "empty_after_trim",
            Self::InvalidFormat => "invalid_format",
        })
    }
}

impl std::error::Error for NormalizationRejection {}

/// Lỗi khi đáp án trong game pack không chuẩn hóa được: lỗi dữ liệu, không phải lỗi người chơi.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AnswerKeyMismatch {
    pub question_type: QuestionType,
    pub rejection: Option<NormalizationRejection>,
}

impl fmt::Display for AnswerKeyMismatch {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "answer key cannot be normalized for {:?}",
            self.question_type
        )
    }
}

impl std::error::Error for AnswerKeyMismatch {}

pub trait AnswerNormalizer {
    /// Chuẩn hóa text comment của người chơi. Pure, deterministic, không panic với mọi input.
    fn normalize(&self, input: &str) -> Result<NormalizedAnswer, NormalizationRejection>;
}

/// Kiểm tra kích thước trước khi chạm vào nội dung.
pub(crate) fn check_input_size(input: &str) -> Result<(), NormalizationRejection> {
    if input.len() > MAX_NORMALIZATION_INPUT_BYTES {
        return Err(NormalizationRejection::InputTooLong);
    }
    Ok(())
}

/// Normalizer theo loại câu hỏi, được khóa cùng cấu hình phiên.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Normalizer {
    ExactWord(ExactWordNormalizer),
    MultipleChoice(MultipleChoiceNormalizer),
    ExactNumber(ExactNumberNormalizer),
}

impl Normalizer {
    pub fn for_question(question_type: QuestionType, number_locale: NumberLocale) -> Self {
        match question_type {
            QuestionType::ExactWord | QuestionType::ImageWord => {
                Self::ExactWord(ExactWordNormalizer)
            }
            QuestionType::MultipleChoice => Self::MultipleChoice(MultipleChoiceNormalizer),
            QuestionType::ExactNumber => {
                Self::ExactNumber(ExactNumberNormalizer::new(number_locale))
            }
        }
    }

    /// Chuẩn hóa đáp án đã lưu trong game pack (định dạng canonical của contract, không theo locale).
    pub fn normalize_answer_key(
        &self,
        question_type: QuestionType,
        answer_key: &AnswerKey,
    ) -> Result<NormalizedAnswer, AnswerKeyMismatch> {
        let mismatch = |rejection| AnswerKeyMismatch {
            question_type,
            rejection,
        };
        match (self, answer_key) {
            (Self::ExactWord(normalizer), AnswerKey::Text(text)) => normalizer
                .normalize(text)
                .map_err(|rejection| mismatch(Some(rejection))),
            (Self::MultipleChoice(_), AnswerKey::Choice(key)) => {
                Ok(NormalizedAnswer::new(key.as_str().to_owned()))
            }
            (Self::ExactNumber(_), AnswerKey::Number(number)) => {
                ExactNumberNormalizer::normalize_canonical(number)
                    .map_err(|rejection| mismatch(Some(rejection)))
            }
            _ => Err(mismatch(None)),
        }
    }
}

impl AnswerNormalizer for Normalizer {
    fn normalize(&self, input: &str) -> Result<NormalizedAnswer, NormalizationRejection> {
        match self {
            Self::ExactWord(normalizer) => normalizer.normalize(input),
            Self::MultipleChoice(normalizer) => normalizer.normalize(input),
            Self::ExactNumber(normalizer) => normalizer.normalize(input),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::question::ChoiceKey;

    #[test]
    fn rejects_oversized_input_before_processing() {
        let oversized = "a".repeat(MAX_NORMALIZATION_INPUT_BYTES + 1);
        for question_type in [
            QuestionType::ExactWord,
            QuestionType::MultipleChoice,
            QuestionType::ExactNumber,
        ] {
            let normalizer = Normalizer::for_question(question_type, NumberLocale::Plain);
            assert_eq!(
                normalizer.normalize(&oversized),
                Err(NormalizationRejection::InputTooLong)
            );
        }
    }

    #[test]
    fn rejects_answer_key_of_wrong_kind() {
        let normalizer = Normalizer::for_question(QuestionType::ExactWord, NumberLocale::Plain);
        let result = normalizer
            .normalize_answer_key(QuestionType::ExactWord, &AnswerKey::Choice(ChoiceKey::A));
        assert!(result.is_err());
    }

    #[test]
    fn image_word_uses_exact_word_rules() {
        assert_eq!(
            Normalizer::for_question(QuestionType::ImageWord, NumberLocale::Plain),
            Normalizer::ExactWord(ExactWordNormalizer)
        );
    }
}
