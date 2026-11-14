use super::{AnswerNormalizer, NormalizationRejection, NormalizedAnswer, check_input_size};
use serde::{Deserialize, Serialize};

/// Quy ước viết số của comment, khóa trước khi bắt đầu phiên.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NumberLocale {
    /// Dấu chấm thập phân, không cho phép phân cách hàng nghìn: `1234.5`.
    #[default]
    Plain,
    /// Dấu chấm thập phân, dấu phẩy hàng nghìn: `1,234.5`.
    English,
    /// Dấu phẩy thập phân, dấu chấm hàng nghìn: `1.234,5`.
    Vietnamese,
}

impl NumberLocale {
    fn decimal_separator(self) -> char {
        match self {
            Self::Plain | Self::English => '.',
            Self::Vietnamese => ',',
        }
    }

    fn grouping_separator(self) -> Option<char> {
        match self {
            Self::Plain => None,
            Self::English => Some(','),
            Self::Vietnamese => Some('.'),
        }
    }
}

/// exact_number: so khớp theo giá trị số. Kết quả canonical không có số 0 thừa ở đầu phần nguyên,
/// không có số 0 thừa ở cuối phần thập phân và `-0` = `0`; nên `08`, `8.0` và `8` khớp nhau.
///
/// Chỉ nhận chữ số ASCII, tối đa một dấu `-` ở đầu; phân cách hàng nghìn phải đúng nhóm 3 chữ số.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ExactNumberNormalizer {
    locale: NumberLocale,
}

impl ExactNumberNormalizer {
    pub fn new(locale: NumberLocale) -> Self {
        Self { locale }
    }

    /// Đáp án trong game pack dùng định dạng contract (`NumberLocale::Plain`) bất kể locale phiên.
    pub fn normalize_canonical(answer: &str) -> Result<NormalizedAnswer, NormalizationRejection> {
        Self::new(NumberLocale::Plain).normalize(answer)
    }
}

impl AnswerNormalizer for ExactNumberNormalizer {
    fn normalize(&self, input: &str) -> Result<NormalizedAnswer, NormalizationRejection> {
        check_input_size(input)?;
        let trimmed = input.trim();
        if trimmed.is_empty() {
            return Err(NormalizationRejection::EmptyAfterTrim);
        }
        let (is_negative, unsigned) = match trimmed.strip_prefix('-') {
            Some(rest) => (true, rest),
            None => (false, trimmed),
        };
        let (integer_part, fraction_part) =
            match unsigned.split_once(self.locale.decimal_separator()) {
                Some((integer, fraction)) => (integer, Some(fraction)),
                None => (unsigned, None),
            };
        let integer_digits = parse_integer_digits(integer_part, self.locale.grouping_separator())?;
        let fraction_digits = match fraction_part {
            Some(digits) if is_ascii_digits(digits) => digits,
            Some(_) => return Err(NormalizationRejection::InvalidFormat),
            None => "",
        };
        Ok(NormalizedAnswer::new(canonical_number(
            is_negative,
            &integer_digits,
            fraction_digits,
        )))
    }
}

fn is_ascii_digits(value: &str) -> bool {
    !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit())
}

/// Phần nguyên chỉ gồm chữ số, hoặc các nhóm 3 chữ số nối bằng dấu phân cách (nhóm đầu 1–3).
fn parse_integer_digits(
    integer_part: &str,
    grouping: Option<char>,
) -> Result<String, NormalizationRejection> {
    if is_ascii_digits(integer_part) {
        return Ok(integer_part.to_owned());
    }
    let separator = grouping.ok_or(NormalizationRejection::InvalidFormat)?;
    let mut groups = integer_part.split(separator);
    let first = groups.next().unwrap_or_default();
    let is_first_valid = is_ascii_digits(first) && first.len() <= 3;
    let mut digits = first.to_owned();
    let mut has_more_groups = false;
    for group in groups {
        if !(is_ascii_digits(group) && group.len() == 3) {
            return Err(NormalizationRejection::InvalidFormat);
        }
        digits.push_str(group);
        has_more_groups = true;
    }
    if is_first_valid && has_more_groups {
        Ok(digits)
    } else {
        Err(NormalizationRejection::InvalidFormat)
    }
}

fn canonical_number(is_negative: bool, integer_digits: &str, fraction_digits: &str) -> String {
    let integer = integer_digits.trim_start_matches('0');
    let integer = if integer.is_empty() { "0" } else { integer };
    let fraction = fraction_digits.trim_end_matches('0');
    let is_zero = integer == "0" && fraction.is_empty();
    let sign = if is_negative && !is_zero { "-" } else { "" };
    if fraction.is_empty() {
        format!("{sign}{integer}")
    } else {
        format!("{sign}{integer}.{fraction}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn normalize(locale: NumberLocale, input: &str) -> Result<String, NormalizationRejection> {
        ExactNumberNormalizer::new(locale)
            .normalize(input)
            .map(|answer| answer.as_str().to_owned())
    }

    #[test]
    fn compares_by_numeric_value() {
        for comment in ["8", " 8 ", "08", "8.0", "008.000"] {
            assert_eq!(
                normalize(NumberLocale::Plain, comment),
                Ok("8".to_owned()),
                "{comment:?}"
            );
        }
        assert_eq!(normalize(NumberLocale::Plain, "-0.0"), Ok("0".to_owned()));
        assert_eq!(
            normalize(NumberLocale::Plain, "-3.140"),
            Ok("-3.14".to_owned())
        );
        assert_eq!(normalize(NumberLocale::Plain, "0.5"), Ok("0.5".to_owned()));
    }

    #[test]
    fn plain_locale_rejects_grouping_and_comma_decimal() {
        for comment in ["1,000", "1.000,5", "3,14"] {
            assert_eq!(
                normalize(NumberLocale::Plain, comment),
                Err(NormalizationRejection::InvalidFormat),
                "{comment:?}"
            );
        }
    }

    #[test]
    fn english_locale_accepts_well_formed_grouping() {
        assert_eq!(
            normalize(NumberLocale::English, "1,234,567.50"),
            Ok("1234567.5".to_owned())
        );
        assert_eq!(
            normalize(NumberLocale::English, "1234"),
            Ok("1234".to_owned())
        );
        for comment in ["1,23", "12,3456", ",123", "1,,234", "1,234,", "1.234,5"] {
            assert_eq!(
                normalize(NumberLocale::English, comment),
                Err(NormalizationRejection::InvalidFormat),
                "{comment:?}"
            );
        }
    }

    #[test]
    fn vietnamese_locale_uses_comma_decimal_and_dot_grouping() {
        assert_eq!(
            normalize(NumberLocale::Vietnamese, "1.234,5"),
            Ok("1234.5".to_owned())
        );
        assert_eq!(
            normalize(NumberLocale::Vietnamese, "3,14"),
            Ok("3.14".to_owned())
        );
        assert_eq!(
            normalize(NumberLocale::Vietnamese, "1.000"),
            Ok("1000".to_owned())
        );
        assert_eq!(
            normalize(NumberLocale::Vietnamese, "1.5"),
            Err(NormalizationRejection::InvalidFormat)
        );
    }

    #[test]
    fn rejects_non_numeric_text() {
        for comment in [
            "tám", "8 chân", "+8", "--8", "8-", "1e3", "٨", "８", "8.", ".5", "-", "1 000",
        ] {
            assert_eq!(
                normalize(NumberLocale::Plain, comment),
                Err(NormalizationRejection::InvalidFormat),
                "{comment:?}"
            );
        }
    }

    #[test]
    fn answer_key_uses_contract_format_independent_of_session_locale() {
        assert_eq!(
            ExactNumberNormalizer::normalize_canonical("3.14")
                .map(|answer| answer.as_str().to_owned()),
            Ok("3.14".to_owned())
        );
        assert_eq!(
            normalize(NumberLocale::Vietnamese, "3,14"),
            Ok("3.14".to_owned())
        );
    }
}
