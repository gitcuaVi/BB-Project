//! Câu hỏi theo `game-pack-content` v1 (có đáp án). Chỉ Rust runtime giữ đáp án; Overlay nhận
//! question view không có đáp án.

use crate::error::{ValidationError, check_text_length};
use crate::ids::{AssetId, QuestionId};
use crate::score::BaseScore;
use crate::time::QuestionDuration;
use serde::{Deserialize, Serialize};

pub const MAX_PROMPT_CHARS: usize = 300;
pub const MAX_TOPIC_CHARS: usize = 80;
pub const MAX_TEXT_ANSWER_CHARS: usize = 100;
pub const MAX_DISPLAY_PATTERN_CHARS: usize = 100;
/// Bằng `round_result.explanation` để công bố nguyên văn.
pub const MAX_EXPLANATION_CHARS: usize = 300;
pub const MAX_CHOICE_LABEL_CHARS: usize = 120;
pub const MIN_CHOICES: usize = 2;
pub const MAX_CHOICES: usize = 4;
const MAX_NUMBER_INTEGER_DIGITS: usize = 15;
const MAX_NUMBER_FRACTION_DIGITS: usize = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QuestionType {
    ExactWord,
    MultipleChoice,
    ExactNumber,
    ImageWord,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Difficulty {
    Easy,
    Normal,
    Hard,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ChoiceKey {
    A,
    B,
    C,
    D,
}

impl ChoiceKey {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::A => "A",
            Self::B => "B",
            Self::C => "C",
            Self::D => "D",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "A" => Some(Self::A),
            "B" => Some(Self::B),
            "C" => Some(Self::C),
            "D" => Some(Self::D),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Choice {
    pub choice_key: ChoiceKey,
    pub label: String,
}

/// Đáp án đã kiểm tra theo loại câu hỏi. Việc so khớp với comment thuộc normalizer (01.02).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum AnswerKey {
    /// exact_word/image_word: đã trim đầu/cuối, giữ khoảng trắng giữa.
    Text(String),
    Choice(ChoiceKey),
    /// exact_number dạng canonical: dấu chấm thập phân, không phân cách hàng nghìn.
    Number(String),
}

impl AnswerKey {
    pub fn as_contract_str(&self) -> &str {
        match self {
            Self::Text(text) | Self::Number(text) => text,
            Self::Choice(key) => key.as_str(),
        }
    }
}

/// Dạng thô đúng field của contract; chỉ dùng làm input cho `Question::try_from` và để serialize.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QuestionRecord {
    pub question_id: QuestionId,
    pub question_type: QuestionType,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub topic: Option<String>,
    pub prompt: String,
    pub answer: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_pattern: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub choices: Option<Vec<Choice>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image_asset_id: Option<AssetId>,
    pub duration_ms: QuestionDuration,
    pub base_score: BaseScore,
    pub difficulty: Difficulty,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub explanation: Option<String>,
    pub is_enabled: bool,
}

/// Câu hỏi đã validate; không thể tạo nếu vi phạm invariant của contract.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "QuestionRecord", into = "QuestionRecord")]
pub struct Question {
    record: QuestionRecord,
    answer_key: AnswerKey,
}

impl Question {
    pub fn id(&self) -> &QuestionId {
        &self.record.question_id
    }

    pub fn question_type(&self) -> QuestionType {
        self.record.question_type
    }

    pub fn prompt(&self) -> &str {
        &self.record.prompt
    }

    pub fn topic(&self) -> Option<&str> {
        self.record.topic.as_deref()
    }

    pub fn answer_key(&self) -> &AnswerKey {
        &self.answer_key
    }

    pub fn display_pattern(&self) -> Option<&str> {
        self.record.display_pattern.as_deref()
    }

    pub fn choices(&self) -> &[Choice] {
        self.record.choices.as_deref().unwrap_or_default()
    }

    pub fn image_asset_id(&self) -> Option<&AssetId> {
        self.record.image_asset_id.as_ref()
    }

    pub fn duration(&self) -> QuestionDuration {
        self.record.duration_ms
    }

    pub fn base_score(&self) -> BaseScore {
        self.record.base_score
    }

    pub fn difficulty(&self) -> Difficulty {
        self.record.difficulty
    }

    pub fn explanation(&self) -> Option<&str> {
        self.record.explanation.as_deref()
    }

    pub fn is_enabled(&self) -> bool {
        self.record.is_enabled
    }
}

impl TryFrom<QuestionRecord> for Question {
    type Error = ValidationError;

    fn try_from(record: QuestionRecord) -> Result<Self, Self::Error> {
        check_text_length("prompt", &record.prompt, 1, MAX_PROMPT_CHARS)?;
        check_optional_text("topic", record.topic.as_deref(), MAX_TOPIC_CHARS)?;
        check_optional_text(
            "display_pattern",
            record.display_pattern.as_deref(),
            MAX_DISPLAY_PATTERN_CHARS,
        )?;
        check_optional_text(
            "explanation",
            record.explanation.as_deref(),
            MAX_EXPLANATION_CHARS,
        )?;
        check_choices_allowed(&record)?;
        if record.question_type == QuestionType::ImageWord && record.image_asset_id.is_none() {
            return Err(ValidationError::Missing {
                field: "image_asset_id",
            });
        }
        let answer_key = parse_answer_key(&record)?;
        Ok(Self { record, answer_key })
    }
}

impl From<Question> for QuestionRecord {
    fn from(question: Question) -> Self {
        question.record
    }
}

fn check_optional_text(
    field: &'static str,
    value: Option<&str>,
    max_chars: usize,
) -> Result<(), ValidationError> {
    value.map_or(Ok(()), |text| check_text_length(field, text, 1, max_chars))
}

fn check_choices_allowed(record: &QuestionRecord) -> Result<(), ValidationError> {
    match (record.question_type, &record.choices) {
        (QuestionType::MultipleChoice, None) => Err(ValidationError::Missing { field: "choices" }),
        (QuestionType::MultipleChoice, Some(choices)) => check_choices(choices),
        (_, Some(_)) => Err(ValidationError::NotAllowed { field: "choices" }),
        (_, None) => Ok(()),
    }
}

fn check_choices(choices: &[Choice]) -> Result<(), ValidationError> {
    if !(MIN_CHOICES..=MAX_CHOICES).contains(&choices.len()) {
        return Err(ValidationError::OutOfRange {
            field: "choices",
            min: MIN_CHOICES as u64,
            max: MAX_CHOICES as u64,
            actual: choices.len() as i128,
        });
    }
    for choice in choices {
        check_text_length("choices.label", &choice.label, 1, MAX_CHOICE_LABEL_CHARS)?;
    }
    let mut keys: Vec<ChoiceKey> = choices.iter().map(|choice| choice.choice_key).collect();
    keys.sort_unstable();
    keys.dedup();
    if keys.len() != choices.len() {
        return Err(ValidationError::Duplicate {
            field: "choices.choice_key",
        });
    }
    Ok(())
}

fn parse_answer_key(record: &QuestionRecord) -> Result<AnswerKey, ValidationError> {
    let answer = record.answer.as_str();
    match record.question_type {
        QuestionType::ExactWord | QuestionType::ImageWord => parse_text_answer(answer),
        QuestionType::MultipleChoice => {
            parse_choice_answer(answer, record.choices.as_deref().unwrap_or_default())
        }
        QuestionType::ExactNumber => parse_number_answer(answer),
    }
}

fn parse_text_answer(answer: &str) -> Result<AnswerKey, ValidationError> {
    check_text_length("answer", answer, 1, MAX_TEXT_ANSWER_CHARS)?;
    if answer.trim() != answer {
        return Err(ValidationError::InvalidFormat { field: "answer" });
    }
    Ok(AnswerKey::Text(answer.to_owned()))
}

fn parse_choice_answer(answer: &str, choices: &[Choice]) -> Result<AnswerKey, ValidationError> {
    let key = ChoiceKey::parse(answer).ok_or(ValidationError::InvalidFormat { field: "answer" })?;
    if !choices.iter().any(|choice| choice.choice_key == key) {
        return Err(ValidationError::Inconsistent {
            rule: "multiple_choice answer must be one of choices",
        });
    }
    Ok(AnswerKey::Choice(key))
}

/// `^-?(0|[1-9][0-9]{0,14})(\.[0-9]{1,6})?$` viết tay để không cần dependency regex.
fn parse_number_answer(answer: &str) -> Result<AnswerKey, ValidationError> {
    let invalid = ValidationError::InvalidFormat { field: "answer" };
    let unsigned = answer.strip_prefix('-').unwrap_or(answer);
    let (integer, fraction) = match unsigned.split_once('.') {
        Some((integer, fraction)) => (integer, Some(fraction)),
        None => (unsigned, None),
    };
    let is_digits = |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
    let is_valid_integer = is_digits(integer)
        && integer.len() <= MAX_NUMBER_INTEGER_DIGITS
        && (integer == "0" || !integer.starts_with('0'));
    let is_valid_fraction = fraction
        .is_none_or(|digits| is_digits(digits) && digits.len() <= MAX_NUMBER_FRACTION_DIGITS);
    if is_valid_integer && is_valid_fraction {
        Ok(AnswerKey::Number(answer.to_owned()))
    } else {
        Err(invalid)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exact_word_record() -> Result<QuestionRecord, ValidationError> {
        Ok(QuestionRecord {
            question_id: QuestionId::new("question-lighter")?,
            question_type: QuestionType::ExactWord,
            topic: Some("Học tiếng Anh".to_owned()),
            prompt: "Cái bật lửa tiếng Anh là gì?".to_owned(),
            answer: "LIGHTER".to_owned(),
            display_pattern: Some("L_G____".to_owned()),
            choices: None,
            image_asset_id: None,
            duration_ms: QuestionDuration::from_millis(10_000)?,
            base_score: BaseScore::new(100)?,
            difficulty: Difficulty::Normal,
            explanation: None,
            is_enabled: true,
        })
    }

    fn choice(key: ChoiceKey, label: &str) -> Choice {
        Choice {
            choice_key: key,
            label: label.to_owned(),
        }
    }

    #[test]
    fn builds_exact_word_question() -> Result<(), ValidationError> {
        let question = Question::try_from(exact_word_record()?)?;
        assert_eq!(
            question.answer_key(),
            &AnswerKey::Text("LIGHTER".to_owned())
        );
        Ok(())
    }

    #[test]
    fn rejects_untrimmed_text_answer() -> Result<(), ValidationError> {
        let record = QuestionRecord {
            answer: " LIGHTER".to_owned(),
            ..exact_word_record()?
        };
        assert_eq!(
            Question::try_from(record),
            Err(ValidationError::InvalidFormat { field: "answer" })
        );
        Ok(())
    }

    #[test]
    fn keeps_inner_space_in_phrase_answer() -> Result<(), ValidationError> {
        let record = QuestionRecord {
            answer: "ICE CREAM".to_owned(),
            ..exact_word_record()?
        };
        assert_eq!(
            Question::try_from(record)?.answer_key(),
            &AnswerKey::Text("ICE CREAM".to_owned())
        );
        Ok(())
    }

    #[test]
    fn rejects_empty_prompt() -> Result<(), ValidationError> {
        let record = QuestionRecord {
            prompt: String::new(),
            ..exact_word_record()?
        };
        assert_eq!(
            Question::try_from(record),
            Err(ValidationError::Empty { field: "prompt" })
        );
        Ok(())
    }

    #[test]
    fn multiple_choice_answer_must_match_an_existing_choice() -> Result<(), ValidationError> {
        let record = QuestionRecord {
            question_type: QuestionType::MultipleChoice,
            answer: "C".to_owned(),
            choices: Some(vec![
                choice(ChoiceKey::A, "TABLE"),
                choice(ChoiceKey::B, "CHAIR"),
            ]),
            ..exact_word_record()?
        };
        assert!(matches!(
            Question::try_from(record),
            Err(ValidationError::Inconsistent { .. })
        ));
        Ok(())
    }

    #[test]
    fn rejects_duplicate_choice_keys() -> Result<(), ValidationError> {
        let record = QuestionRecord {
            question_type: QuestionType::MultipleChoice,
            answer: "A".to_owned(),
            choices: Some(vec![
                choice(ChoiceKey::A, "TABLE"),
                choice(ChoiceKey::A, "CHAIR"),
            ]),
            ..exact_word_record()?
        };
        assert_eq!(
            Question::try_from(record),
            Err(ValidationError::Duplicate {
                field: "choices.choice_key"
            })
        );
        Ok(())
    }

    #[test]
    fn rejects_choices_on_exact_word() -> Result<(), ValidationError> {
        let record = QuestionRecord {
            choices: Some(vec![choice(ChoiceKey::A, "X"), choice(ChoiceKey::B, "Y")]),
            ..exact_word_record()?
        };
        assert_eq!(
            Question::try_from(record),
            Err(ValidationError::NotAllowed { field: "choices" })
        );
        Ok(())
    }

    #[test]
    fn image_word_requires_asset() -> Result<(), ValidationError> {
        let record = QuestionRecord {
            question_type: QuestionType::ImageWord,
            ..exact_word_record()?
        };
        assert_eq!(
            Question::try_from(record),
            Err(ValidationError::Missing {
                field: "image_asset_id"
            })
        );
        Ok(())
    }

    #[test]
    fn validates_canonical_number_answers() -> Result<(), ValidationError> {
        for valid in ["0", "8", "-12", "3.14", "123456789012345", "0.000001"] {
            let record = QuestionRecord {
                question_type: QuestionType::ExactNumber,
                answer: valid.to_owned(),
                ..exact_word_record()?
            };
            assert!(
                Question::try_from(record).is_ok(),
                "{valid} should be valid"
            );
        }
        for invalid in [
            "",
            "-",
            "08",
            "1,000",
            "1.",
            ".5",
            "1.2345678",
            "1e3",
            "+1",
            "1234567890123456",
            " 8",
        ] {
            let record = QuestionRecord {
                question_type: QuestionType::ExactNumber,
                answer: invalid.to_owned(),
                ..exact_word_record()?
            };
            assert!(
                Question::try_from(record).is_err(),
                "{invalid} should be invalid"
            );
        }
        Ok(())
    }
}
