//! Đáp án từ một comment đã qua dedup tại Engine. Text giữ nguyên văn: chuẩn hóa thuộc 01.02.

use crate::error::{ValidationError, check_text_length};
use crate::ids::{EventId, RoundId};
use crate::participant::Participant;
use crate::time::MonotonicMs;

/// Giới hạn text comment của PlatformEvent v1.
pub const MAX_ANSWER_TEXT_CHARS: usize = 500;

/// Text comment chưa chuẩn hóa (không trim), 1–500 code point.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AnswerText(String);

impl AnswerText {
    pub fn new(value: impl Into<String>) -> Result<Self, ValidationError> {
        let value = value.into();
        check_text_length("text", &value, 1, MAX_ANSWER_TEXT_CHARS)?;
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnswerEvent {
    event_id: EventId,
    round_id: RoundId,
    participant: Participant,
    text: AnswerText,
    /// `local_received_at_monotonic_ms`: nguồn duy nhất cho cửa sổ đáp án và người nhanh nhất.
    received_at: MonotonicMs,
}

impl AnswerEvent {
    pub fn new(
        event_id: EventId,
        round_id: RoundId,
        participant: Participant,
        text: AnswerText,
        received_at: MonotonicMs,
    ) -> Self {
        Self {
            event_id,
            round_id,
            participant,
            text,
            received_at,
        }
    }

    pub fn event_id(&self) -> &EventId {
        &self.event_id
    }

    pub fn round_id(&self) -> &RoundId {
        &self.round_id
    }

    pub fn participant(&self) -> &Participant {
        &self.participant
    }

    pub fn text(&self) -> &AnswerText {
        &self.text
    }

    pub fn received_at(&self) -> MonotonicMs {
        self.received_at
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_empty_and_oversized_text() {
        assert_eq!(
            AnswerText::new(""),
            Err(ValidationError::Empty { field: "text" })
        );
        assert!(AnswerText::new("a".repeat(MAX_ANSWER_TEXT_CHARS + 1)).is_err());
    }

    #[test]
    fn keeps_raw_text_including_whitespace_and_emoji() {
        let text = AnswerText::new(" lighter 🔥 ").map(|text| text.as_str().to_owned());
        assert_eq!(text, Ok(" lighter 🔥 ".to_owned()));
    }
}
