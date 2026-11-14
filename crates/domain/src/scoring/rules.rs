use super::window::AnswerWindow;
use crate::error::{ValidationError, integer_in_range};
use crate::normalization::NumberLocale;
use crate::score::{BaseScore, Score};
use crate::time::MonotonicMs;

pub const MAX_SPEED_BONUS: u32 = 10_000;
/// Giá trị trong công thức ban đầu (kế hoạch tổng mục 10).
pub const DEFAULT_MAX_SPEED_BONUS: u32 = 50;

/// Chính sách khi một người gửi nhiều comment trong một vòng. Khóa trước khi bắt đầu phiên.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum AnswerPolicy {
    /// Chỉ đáp án hợp lệ đầu tiên (theo thời điểm nhận) của mỗi người được chấm; sau đó
    /// mọi comment không đổi kết quả. Ngăn spam cả từ điển tới khi trúng.
    #[default]
    FirstAnswerOnly,
}

/// Rule chấm điểm khóa theo game pack/phiên.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScoringRules {
    max_speed_bonus: u32,
    answer_policy: AnswerPolicy,
    number_locale: NumberLocale,
}

impl ScoringRules {
    pub fn new(
        max_speed_bonus: u32,
        answer_policy: AnswerPolicy,
        number_locale: NumberLocale,
    ) -> Result<Self, ValidationError> {
        integer_in_range(
            "max_speed_bonus",
            i128::from(max_speed_bonus),
            0,
            u64::from(MAX_SPEED_BONUS),
        )?;
        Ok(Self {
            max_speed_bonus,
            answer_policy,
            number_locale,
        })
    }

    pub fn max_speed_bonus(self) -> u32 {
        self.max_speed_bonus
    }

    pub fn answer_policy(self) -> AnswerPolicy {
        self.answer_policy
    }

    pub fn number_locale(self) -> NumberLocale {
        self.number_locale
    }

    /// `base_score + floor(max_bonus × remaining / duration)`, toàn bộ bằng integer.
    /// `None` nếu `received_at` nằm ngoài cửa sổ.
    pub fn score_correct_answer(
        self,
        base_score: BaseScore,
        window: AnswerWindow,
        received_at: MonotonicMs,
    ) -> Option<Score> {
        let remaining = u128::from(window.remaining_ms(received_at)?);
        let bonus = u128::from(self.max_speed_bonus) * remaining / u128::from(window.length_ms());
        let total = u128::from(u32::from(base_score)) + bonus;
        // base ≤ 10.000 và bonus ≤ 10.000 nên tổng luôn nằm trong giới hạn Score.
        u32::try_from(total)
            .ok()
            .and_then(|value| Score::new(value).ok())
    }
}

impl Default for ScoringRules {
    fn default() -> Self {
        Self {
            max_speed_bonus: DEFAULT_MAX_SPEED_BONUS,
            answer_policy: AnswerPolicy::FirstAnswerOnly,
            number_locale: NumberLocale::Plain,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn window(from: u64, until: u64) -> Result<AnswerWindow, ValidationError> {
        AnswerWindow::new(MonotonicMs::new(from)?, MonotonicMs::new(until)?)
    }

    fn score(
        rules: ScoringRules,
        base: u32,
        window: AnswerWindow,
        at: u64,
    ) -> Result<Option<u32>, ValidationError> {
        Ok(rules
            .score_correct_answer(BaseScore::new(base)?, window, MonotonicMs::new(at)?)
            .map(u32::from))
    }

    #[test]
    fn matches_plan_example() -> Result<(), ValidationError> {
        // base 100, bonus 50, 10 giây, trả lời sau 2 giây → 100 + floor(50 × 8/10) = 140.
        assert_eq!(
            score(ScoringRules::default(), 100, window(0, 10_000)?, 2_000)?,
            Some(140)
        );
        Ok(())
    }

    #[test]
    fn bonus_is_full_at_open_and_zero_at_close() -> Result<(), ValidationError> {
        let rules = ScoringRules::default();
        assert_eq!(score(rules, 100, window(1_000, 11_000)?, 1_000)?, Some(150));
        assert_eq!(
            score(rules, 100, window(1_000, 11_000)?, 11_000)?,
            Some(100)
        );
        Ok(())
    }

    #[test]
    fn floors_fractional_bonus() -> Result<(), ValidationError> {
        // 50 × 3333 / 10000 = 16.665 → 16.
        assert_eq!(
            score(ScoringRules::default(), 100, window(0, 10_000)?, 6_667)?,
            Some(116)
        );
        Ok(())
    }

    #[test]
    fn no_score_outside_window() -> Result<(), ValidationError> {
        let rules = ScoringRules::default();
        assert_eq!(score(rules, 100, window(1_000, 11_000)?, 999)?, None);
        assert_eq!(score(rules, 100, window(1_000, 11_000)?, 11_001)?, None);
        Ok(())
    }

    #[test]
    fn maximum_values_do_not_overflow() -> Result<(), ValidationError> {
        let rules = ScoringRules::new(
            MAX_SPEED_BONUS,
            AnswerPolicy::FirstAnswerOnly,
            NumberLocale::Plain,
        )?;
        assert_eq!(score(rules, 10_000, window(0, 120_000)?, 0)?, Some(20_000));
        assert!(
            ScoringRules::new(
                MAX_SPEED_BONUS + 1,
                AnswerPolicy::FirstAnswerOnly,
                NumberLocale::Plain
            )
            .is_err()
        );
        Ok(())
    }
}
