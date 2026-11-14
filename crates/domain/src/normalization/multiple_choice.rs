use super::{AnswerNormalizer, NormalizationRejection, NormalizedAnswer, check_input_size};
use crate::question::ChoiceKey;

/// multiple_choice: sau khi trim, comment phải là đúng một ký tự A/B/C/D (không phân biệt hoa thường).
///
/// "B.", "đáp án B", "B C" hay chữ full-width "Ｂ" đều không phải lựa chọn hợp lệ.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MultipleChoiceNormalizer;

impl AnswerNormalizer for MultipleChoiceNormalizer {
    fn normalize(&self, input: &str) -> Result<NormalizedAnswer, NormalizationRejection> {
        check_input_size(input)?;
        let trimmed = input.trim();
        if trimmed.is_empty() {
            return Err(NormalizationRejection::EmptyAfterTrim);
        }
        let key = ChoiceKey::parse(&trimmed.to_ascii_uppercase())
            .ok_or(NormalizationRejection::InvalidFormat)?;
        Ok(NormalizedAnswer::new(key.as_str().to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn normalize(input: &str) -> Result<String, NormalizationRejection> {
        MultipleChoiceNormalizer
            .normalize(input)
            .map(|answer| answer.as_str().to_owned())
    }

    #[test]
    fn accepts_single_choice_letter_in_any_case() {
        assert_eq!(normalize("b"), Ok("B".to_owned()));
        assert_eq!(normalize(" B "), Ok("B".to_owned()));
        assert_eq!(normalize("d"), Ok("D".to_owned()));
    }

    #[test]
    fn rejects_anything_that_is_not_exactly_one_choice() {
        for comment in ["B.", "đáp án B", "B C", "AB", "E", "1", "Ｂ", "b🔥"] {
            assert_eq!(
                normalize(comment),
                Err(NormalizationRejection::InvalidFormat),
                "{comment:?}"
            );
        }
    }

    #[test]
    fn rejects_empty_comment() {
        assert_eq!(normalize("  "), Err(NormalizationRejection::EmptyAfterTrim));
    }
}
