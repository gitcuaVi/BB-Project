//! Conformance suite dùng chung cho mọi connector (YouTube, TikTok, simulator). Connector chạy
//! các hàm này trong test của mình với event đã ghi lại (recorded fixtures).
//!
//! Kiểm tra:
//! 1. Mọi event normalize được, không vi phạm capability đã khai.
//! 2. `event_id` ổn định: cùng ID thì cùng nội dung (at-least-once được phép, đổi nội dung thì không).
//! 3. Connector có `resume` thì mọi lô có cursor.
//! 4. Resume từ cursor của lô k không làm mất event nào sau lô k.
//! 5. Mapping từ payload nền tảng là deterministic.

use crate::capabilities::ConnectorCapabilities;
use crate::connector::InboundBatch;
use crate::normalize::{
    InboundEvent, NormalizationContext, ReceiveStamp, RejectionReason, normalize_event,
};
use crate::timestamp::UtcTimestamp;
use live_quiz_domain::{MonotonicMs, Platform};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConformanceViolation {
    Rejected {
        event_id: String,
        reason: RejectionReason,
    },
    UnstableEventId {
        event_id: String,
    },
    MissingCursor {
        batch_index: usize,
    },
    LostAfterResume {
        event_id: String,
    },
    NonDeterministicMapping {
        sample_index: usize,
    },
    InvalidResumePoint {
        batch_index: usize,
    },
}

fn fixed_stamp() -> Option<ReceiveStamp> {
    Some(ReceiveStamp {
        occurred_at: UtcTimestamp::parse("2026-01-01T00:00:00.000Z").ok()?,
        local_received_at: MonotonicMs::new(0).ok()?,
    })
}

/// Kiểm tra 1–3 trên toàn bộ luồng lô mà connector phát ra.
pub fn check_stream(
    platform: Platform,
    capabilities: ConnectorCapabilities,
    batches: &[InboundBatch],
) -> Vec<ConformanceViolation> {
    let mut violations = Vec::new();
    let Some(stamp) = fixed_stamp() else {
        return violations;
    };
    let context = NormalizationContext {
        platform,
        capabilities,
    };
    let mut first_seen: HashMap<&str, &InboundEvent> = HashMap::new();
    for (batch_index, batch) in batches.iter().enumerate() {
        if capabilities.resume && batch.cursor.is_none() {
            violations.push(ConformanceViolation::MissingCursor { batch_index });
        }
        for event in &batch.events {
            if let Err(reason) = normalize_event(context, event.clone(), stamp.clone()) {
                violations.push(ConformanceViolation::Rejected {
                    event_id: event.event_id.clone(),
                    reason,
                });
            }
            match first_seen.get(event.event_id.as_str()) {
                Some(previous) if *previous != event => {
                    violations.push(ConformanceViolation::UnstableEventId {
                        event_id: event.event_id.clone(),
                    });
                }
                Some(_) => {}
                None => {
                    first_seen.insert(event.event_id.as_str(), event);
                }
            }
        }
    }
    violations
}

/// Kiểm tra 4: `resumed` là các lô nhận được sau khi reconnect từ cursor của `full[resume_after]`.
pub fn check_resume(
    full: &[InboundBatch],
    resume_after: usize,
    resumed: &[InboundBatch],
) -> Vec<ConformanceViolation> {
    if resume_after >= full.len() {
        return vec![ConformanceViolation::InvalidResumePoint {
            batch_index: resume_after,
        }];
    }
    let delivered: HashSet<&str> = resumed
        .iter()
        .flat_map(|batch| batch.events.iter().map(|event| event.event_id.as_str()))
        .collect();
    full[resume_after + 1..]
        .iter()
        .flat_map(|batch| &batch.events)
        .filter(|event| !delivered.contains(event.event_id.as_str()))
        .map(|event| ConformanceViolation::LostAfterResume {
            event_id: event.event_id.clone(),
        })
        .collect()
}

/// Kiểm tra 5: map mỗi payload hai lần phải ra cùng kết quả (ID sinh ổn định, không phụ thuộc giờ).
pub fn check_deterministic_mapping<R>(
    samples: &[R],
    mut map: impl FnMut(&R) -> Option<InboundEvent>,
) -> Vec<ConformanceViolation> {
    samples
        .iter()
        .enumerate()
        .filter(|(_, sample)| map(sample) != map(sample))
        .map(|(sample_index, _)| ConformanceViolation::NonDeterministicMapping { sample_index })
        .collect()
}
