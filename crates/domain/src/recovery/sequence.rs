use crate::ValidationError;
use serde::{Deserialize, Serialize};

pub const MAX_EVENT_SEQUENCE: u64 = 9_007_199_254_740_991;

/// Durable session order. Zero denotes an empty journal, never an actual event.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "u64", into = "u64")]
pub struct EventSequence(u64);

impl EventSequence {
    pub const ZERO: Self = Self(0);

    pub fn new(value: u64) -> Result<Self, ValidationError> {
        if value > MAX_EVENT_SEQUENCE {
            return Err(ValidationError::OutOfRange {
                field: "event_sequence",
                min: 0,
                max: MAX_EVENT_SEQUENCE,
                actual: i128::from(value),
            });
        }
        Ok(Self(value))
    }

    pub fn get(self) -> u64 {
        self.0
    }

    pub fn next(self) -> Result<Self, ValidationError> {
        Self::new(self.0 + 1)
    }
}

impl TryFrom<u64> for EventSequence {
    type Error = ValidationError;
    fn try_from(value: u64) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl From<EventSequence> for u64 {
    fn from(value: EventSequence) -> Self {
        value.0
    }
}
