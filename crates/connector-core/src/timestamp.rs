//! UTC ISO-8601 với hậu tố `Z` (contract `utc_timestamp`). Chỉ dùng cho audit; thứ tự trong
//! phiên luôn theo `local_received_at_monotonic_ms`.

use live_quiz_domain::ValidationError;
use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct UtcTimestamp(String);

impl UtcTimestamp {
    /// `YYYY-MM-DDTHH:MM:SS[.fraction]Z`, kiểm tra khoảng giá trị từng thành phần.
    pub fn parse(value: impl Into<String>) -> Result<Self, ValidationError> {
        let value = value.into();
        if is_rfc3339_utc(&value) {
            Ok(Self(value))
        } else {
            Err(ValidationError::InvalidFormat {
                field: "utc_timestamp",
            })
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

fn digits(value: &str, range: std::ops::Range<usize>) -> Option<u32> {
    let part = value.get(range)?;
    if part.bytes().all(|byte| byte.is_ascii_digit()) {
        part.parse().ok()
    } else {
        None
    }
}

fn is_leap_year(year: u32) -> bool {
    (year.is_multiple_of(4) && !year.is_multiple_of(100)) || year.is_multiple_of(400)
}

fn days_in_month(year: u32, month: u32) -> u32 {
    match month {
        2 if is_leap_year(year) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

fn is_rfc3339_utc(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.len() < 20 || bytes.get(4) != Some(&b'-') || bytes.get(7) != Some(&b'-') {
        return false;
    }
    if bytes.get(10) != Some(&b'T') || bytes.get(13) != Some(&b':') || bytes.get(16) != Some(&b':')
    {
        return false;
    }
    let (Some(year), Some(month), Some(day), Some(hour), Some(minute), Some(second)) = (
        digits(value, 0..4),
        digits(value, 5..7),
        digits(value, 8..10),
        digits(value, 11..13),
        digits(value, 14..16),
        digits(value, 17..19),
    ) else {
        return false;
    };
    let is_date_valid = (1..=12).contains(&month) && day >= 1 && day <= days_in_month(year, month);
    let is_time_valid = hour <= 23 && minute <= 59 && second <= 60;
    let rest = value.get(19..).unwrap_or_default();
    let is_suffix_valid = match rest.strip_suffix('Z') {
        Some("") => true,
        Some(fraction) => fraction.strip_prefix('.').is_some_and(|digits| {
            !digits.is_empty()
                && digits.len() <= 9
                && digits.bytes().all(|byte| byte.is_ascii_digit())
        }),
        None => false,
    };
    is_date_valid && is_time_valid && is_suffix_valid
}

impl TryFrom<String> for UtcTimestamp {
    type Error = ValidationError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::parse(value)
    }
}

impl From<UtcTimestamp> for String {
    fn from(timestamp: UtcTimestamp) -> Self {
        timestamp.0
    }
}

impl fmt::Display for UtcTimestamp {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_utc_with_and_without_fraction() {
        for value in [
            "2026-11-14T12:00:05Z",
            "2026-11-14T12:00:05.123Z",
            "2024-02-29T23:59:60.5Z",
        ] {
            assert!(UtcTimestamp::parse(value).is_ok(), "{value}");
        }
    }

    #[test]
    fn rejects_non_utc_or_malformed_values() {
        for value in [
            "2026-11-14T12:00:05+07:00",
            "2026-11-14 12:00:05Z",
            "2026-11-14T12:00:05",
            "2026-13-01T00:00:00Z",
            "2025-02-29T00:00:00Z",
            "2026-11-14T24:00:00Z",
            "2026-11-14T12:00:05.Z",
            "2026-11-14T12:00:05.1234567890Z",
            "",
            "２026-11-14T12:00:05Z",
        ] {
            assert!(UtcTimestamp::parse(value).is_err(), "{value}");
        }
    }
}
