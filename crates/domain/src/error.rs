use std::fmt;

/// Lỗi khi tạo value object/entity vi phạm invariant. `field` là tên field theo contract v1.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValidationError {
    Empty {
        field: &'static str,
    },
    TooLong {
        field: &'static str,
        max_chars: usize,
    },
    OutOfRange {
        field: &'static str,
        min: u64,
        max: u64,
        actual: i128,
    },
    InvalidFormat {
        field: &'static str,
    },
    Missing {
        field: &'static str,
    },
    NotAllowed {
        field: &'static str,
    },
    Duplicate {
        field: &'static str,
    },
    Inconsistent {
        rule: &'static str,
    },
}

impl fmt::Display for ValidationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty { field } => write!(formatter, "{field} must not be empty"),
            Self::TooLong { field, max_chars } => {
                write!(formatter, "{field} must be at most {max_chars} characters")
            }
            Self::OutOfRange {
                field,
                min,
                max,
                actual,
            } => {
                write!(formatter, "{field} must be in {min}..={max}, got {actual}")
            }
            Self::InvalidFormat { field } => write!(formatter, "{field} has an invalid format"),
            Self::Missing { field } => write!(formatter, "{field} is required"),
            Self::NotAllowed { field } => write!(formatter, "{field} is not allowed here"),
            Self::Duplicate { field } => write!(formatter, "{field} contains duplicates"),
            Self::Inconsistent { rule } => write!(formatter, "inconsistent values: {rule}"),
        }
    }
}

impl std::error::Error for ValidationError {}

/// Kiểm tra độ dài theo code point, giống `minLength`/`maxLength` của JSON Schema.
pub(crate) fn check_text_length(
    field: &'static str,
    value: &str,
    min_chars: usize,
    max_chars: usize,
) -> Result<(), ValidationError> {
    let length = value.chars().count();
    if length < min_chars {
        return Err(ValidationError::Empty { field });
    }
    if length > max_chars {
        return Err(ValidationError::TooLong { field, max_chars });
    }
    Ok(())
}

/// Số nguyên từ input (có thể âm hoặc rất lớn) → `u64` trong khoảng cho phép.
pub(crate) fn integer_in_range(
    field: &'static str,
    value: i128,
    min: u64,
    max: u64,
) -> Result<u64, ValidationError> {
    check_range(field, value, min, max)?;
    u64::try_from(value).map_err(|_| ValidationError::OutOfRange {
        field,
        min,
        max,
        actual: value,
    })
}

pub(crate) fn check_range(
    field: &'static str,
    value: i128,
    min: u64,
    max: u64,
) -> Result<(), ValidationError> {
    if value < i128::from(min) || value > i128::from(max) {
        return Err(ValidationError::OutOfRange {
            field,
            min,
            max,
            actual: value,
        });
    }
    Ok(())
}
