use super::{AnswerNormalizer, NormalizationRejection, NormalizedAnswer, check_input_size};
use unicode_normalization::UnicodeNormalization;

/// exact_word/image_word: trim đầu/cuối → NFC → chữ hoa Unicode (không phụ thuộc locale) → NFC.
///
/// Không gộp/xóa khoảng trắng giữa, không bỏ dấu câu hay emoji, không sửa chính tả.
/// NFC chỉ hợp nhất các cách mã hóa tương đương chuẩn của cùng một chữ (ví dụ "ậ" dựng sẵn và
/// "a" + dấu tổ hợp); không bỏ dấu tiếng Việt.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ExactWordNormalizer;

impl AnswerNormalizer for ExactWordNormalizer {
    fn normalize(&self, input: &str) -> Result<NormalizedAnswer, NormalizationRejection> {
        check_input_size(input)?;
        let trimmed = input.trim();
        if trimmed.is_empty() {
            return Err(NormalizationRejection::EmptyAfterTrim);
        }
        let composed: String = trimmed.nfc().collect();
        // Chữ hoa có thể tạo chuỗi không còn ở dạng NFC (ví dụ ǰ → J + dấu), nên NFC lần nữa.
        let normalized: String = composed.to_uppercase().nfc().collect();
        Ok(NormalizedAnswer::new(normalized))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn normalize(input: &str) -> Result<String, NormalizationRejection> {
        ExactWordNormalizer
            .normalize(input)
            .map(|answer| answer.as_str().to_owned())
    }

    fn matches(comment: &str, answer: &str) -> bool {
        matches!((normalize(comment), normalize(answer)), (Ok(left), Ok(right)) if left == right)
    }

    #[test]
    fn plan_examples_for_lighter() {
        let cases = [
            ("lighter", true),
            (" LIGHTER ", true),
            (" lighter ", true),
            ("LiGhTeR", true),
            ("a lighter", false),
            ("lightr", false),
            ("light er", false),
            ("bật lửa", false),
            ("đáp án lighter", false),
        ];
        for (comment, expected) in cases {
            assert_eq!(matches(comment, "LIGHTER"), expected, "comment {comment:?}");
        }
    }

    #[test]
    fn keeps_inner_whitespace_exactly() {
        assert!(matches("ice cream", "ICE CREAM"));
        assert!(!matches("ice  cream", "ICE CREAM"));
        assert!(!matches("icecream", "ICE CREAM"));
        assert!(!matches("ice\u{00A0}cream", "ICE CREAM"));
    }

    #[test]
    fn trims_unicode_whitespace_at_both_ends() {
        assert!(matches("\u{3000}lighter\u{00A0}\t\n", "LIGHTER"));
    }

    #[test]
    fn does_not_strip_punctuation_emoji_or_invisible_characters() {
        assert!(!matches("lighter!", "LIGHTER"));
        assert!(!matches("lighter🔥", "LIGHTER"));
        assert!(!matches("🔥 lighter", "LIGHTER"));
        assert!(!matches("lighter\u{200B}", "LIGHTER"));
    }

    #[test]
    fn vietnamese_matches_regardless_of_composition_and_case() {
        let precomposed = "bật lửa";
        let decomposed = "ba\u{0323}\u{0302}t lu\u{031B}\u{0309}a";
        assert_ne!(precomposed, decomposed);
        assert!(matches(decomposed, "BẬT LỬA"));
        assert!(matches(precomposed, "BẬT LỬA"));
    }

    #[test]
    fn keeps_vietnamese_diacritics_significant() {
        assert!(!matches("bat lua", "BẬT LỬA"));
        assert!(!matches("bật lữa", "BẬT LỬA"));
    }

    #[test]
    fn uppercases_with_full_unicode_mapping() {
        assert_eq!(normalize("straße"), Ok("STRASSE".to_owned()));
        assert_eq!(normalize("đ"), Ok("Đ".to_owned()));
        assert_eq!(normalize("ǰ"), Ok("J\u{030C}".to_owned()));
    }

    #[test]
    fn rejects_empty_and_whitespace_only_comments() {
        assert_eq!(normalize(""), Err(NormalizationRejection::EmptyAfterTrim));
        assert_eq!(
            normalize(" \t\u{3000} "),
            Err(NormalizationRejection::EmptyAfterTrim)
        );
    }

    #[test]
    fn emoji_only_comment_is_a_normal_non_matching_answer() {
        assert_eq!(normalize("👍🏽"), Ok("👍🏽".to_owned()));
    }
}
