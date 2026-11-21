//! Timeline event: fixture JSONL (06.01) và kiểm tra tối thiểu trước khi gửi.
use serde_json::Value;
use std::fmt;

/// Giới hạn để tool không đọc file vô hạn vào memory.
pub const MAX_EVENTS: usize = 100_000;
pub const MAX_LINE_BYTES: usize = 16 * 1024;

/// Một PlatformEvent v1 với offset so với đầu timeline.
#[derive(Debug, Clone, PartialEq)]
pub struct TimedEvent {
    pub offset_ms: u64,
    pub event: Value,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FixtureError {
    TooManyEvents,
    Line { line: usize, reason: &'static str },
}
impl fmt::Display for FixtureError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooManyEvents => write!(f, "fixture exceeds {MAX_EVENTS} events"),
            Self::Line { line, reason } => write!(f, "fixture line {line}: {reason}"),
        }
    }
}
impl std::error::Error for FixtureError {}

/// Mỗi dòng không rỗng là một PlatformEvent JSON. Offset lấy từ
/// `local_received_at_monotonic_ms` gốc (tương đối với dòng đầu), phải không giảm.
/// Schema đầy đủ do Engine kiểm khi nhận; ở đây chỉ kiểm field cần cho phát lại.
pub fn load_jsonl(text: &str) -> Result<Vec<TimedEvent>, FixtureError> {
    let mut events = Vec::new();
    let mut origin = None;
    let mut previous = 0;
    for (index, raw) in text.lines().enumerate() {
        let line = index + 1;
        let raw = raw.trim();
        if raw.is_empty() {
            continue;
        }
        let fail = |reason| FixtureError::Line { line, reason };
        if raw.len() > MAX_LINE_BYTES {
            return Err(fail("line exceeds 16 KiB"));
        }
        if events.len() == MAX_EVENTS {
            return Err(FixtureError::TooManyEvents);
        }
        let event: Value = serde_json::from_str(raw).map_err(|_| fail("invalid JSON"))?;
        if !event.is_object() || !event["event_id"].is_string() {
            return Err(fail("event must be an object with string event_id"));
        }
        let received = event["local_received_at_monotonic_ms"]
            .as_u64()
            .ok_or(fail("missing local_received_at_monotonic_ms"))?;
        let origin = *origin.get_or_insert(received);
        let offset = received
            .checked_sub(origin)
            .filter(|offset| *offset >= previous)
            .ok_or(fail("local_received_at_monotonic_ms must not decrease"))?;
        previous = offset;
        events.push(TimedEvent {
            offset_ms: offset,
            event,
        });
    }
    Ok(events)
}

/// Ghi timeline thành JSONL; `local_received_at_monotonic_ms` = offset để đọc lại được.
pub fn to_jsonl(events: &[TimedEvent]) -> String {
    events
        .iter()
        .map(|timed| {
            let mut event = timed.event.clone();
            event["local_received_at_monotonic_ms"] = timed.offset_ms.into();
            format!("{event}\n")
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(id: &str, at: u64) -> String {
        format!(r#"{{"event_id":"{id}","local_received_at_monotonic_ms":{at}}}"#)
    }

    #[test]
    fn offsets_are_relative_and_round_trip_through_jsonl() -> Result<(), FixtureError> {
        let text = format!(
            "{}\n\n{}\n{}\n",
            line("a", 5000),
            line("b", 5000),
            line("c", 7500)
        );
        let events = load_jsonl(&text)?;
        assert_eq!(
            events.iter().map(|e| e.offset_ms).collect::<Vec<_>>(),
            vec![0, 0, 2500]
        );
        // to_jsonl chuẩn hóa thời gian về offset: giữ offset, và đọc/ghi lại là ổn định.
        let normalized = load_jsonl(&to_jsonl(&events))?;
        assert_eq!(
            normalized.iter().map(|e| e.offset_ms).collect::<Vec<_>>(),
            vec![0, 0, 2500]
        );
        assert_eq!(normalized[2].event["local_received_at_monotonic_ms"], 2500);
        assert_eq!(load_jsonl(&to_jsonl(&normalized))?, normalized);
        Ok(())
    }

    #[test]
    fn rejects_decreasing_time_bad_json_missing_fields_with_line_numbers() {
        for (text, line, reason) in [
            (
                format!("{}\n{}", line("a", 10), line("b", 9)),
                2,
                "local_received_at_monotonic_ms must not decrease",
            ),
            ("{".to_owned(), 1, "invalid JSON"),
            (
                "[]".to_owned(),
                1,
                "event must be an object with string event_id",
            ),
            (
                r#"{"event_id":"a"}"#.to_owned(),
                1,
                "missing local_received_at_monotonic_ms",
            ),
        ] {
            assert_eq!(
                load_jsonl(&text),
                Err(FixtureError::Line { line, reason }),
                "{text}"
            );
        }
        let long = format!(r#"{{"event_id":"{}"}}"#, "x".repeat(MAX_LINE_BYTES));
        assert!(matches!(
            load_jsonl(&long),
            Err(FixtureError::Line { line: 1, .. })
        ));
    }
}
