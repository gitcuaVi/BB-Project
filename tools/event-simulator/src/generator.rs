//! Kịch bản có seed (06.02): user/comment ngẫu nhiên, đáp án đúng/sai/spam/trùng ID, burst cuối vòng.
use crate::rng::SeededRng;
use crate::timeline::{MAX_EVENTS, TimedEvent};
use serde::Deserialize;
use serde_json::{Value, json};
use std::fmt;

/// Engine thay `occurred_at` bằng clock của worker; giá trị này chỉ để event đúng schema.
const PLACEHOLDER_OCCURRED_AT: &str = "2026-01-01T00:00:00.000Z";
const MAX_USERS: u32 = 10_000;
const MAX_TEXT_CHARS: usize = 500;

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Burst {
    /// Số comment dồn vào cuối kịch bản.
    pub comments: u32,
    /// Độ dài cửa sổ burst (ms) tính ngược từ cuối kịch bản.
    pub window_ms: u64,
}

/// File JSON mô tả kịch bản. Tỷ lệ tính theo phần nghìn.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scenario {
    pub seed: u64,
    #[serde(default = "default_platform")]
    pub platform: String,
    #[serde(default = "default_room")]
    pub room_id: String,
    pub users: u32,
    pub comments: u32,
    pub duration_ms: u64,
    #[serde(default)]
    pub correct_answers: Vec<String>,
    #[serde(default)]
    pub wrong_answers: Vec<String>,
    #[serde(default)]
    pub correct_permille: u16,
    #[serde(default)]
    pub spam_permille: u16,
    /// Gửi lại một event cũ nguyên vẹn (cùng event_id), như connector reconnect.
    #[serde(default)]
    pub duplicate_permille: u16,
    #[serde(default)]
    pub burst: Option<Burst>,
}
fn default_platform() -> String {
    "simulator".into()
}
fn default_room() -> String {
    "sim-room-1".into()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScenarioError {
    Users,
    TooManyEvents,
    Duration,
    Ratios,
    MissingAnswers,
    AnswerTooLong,
}
impl fmt::Display for ScenarioError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Users => "users must be 1..=10000",
            Self::TooManyEvents => "comments + burst must be <= 100000",
            Self::Duration => "duration_ms must be >= 1 and burst window <= duration",
            Self::Ratios => "correct + spam + duplicate permille must be <= 1000",
            Self::MissingAnswers => {
                "correct_answers/wrong_answers needed for the configured ratios"
            }
            Self::AnswerTooLong => "answers must be 1..=500 characters",
        })
    }
}
impl std::error::Error for ScenarioError {}

#[derive(Clone, Copy)]
enum Kind {
    Correct,
    Wrong,
    Spam,
}

impl Scenario {
    fn validate(&self) -> Result<u32, ScenarioError> {
        if !(1..=MAX_USERS).contains(&self.users) {
            return Err(ScenarioError::Users);
        }
        let burst = self.burst.as_ref().map_or(0, |burst| burst.comments);
        let total = self
            .comments
            .checked_add(burst)
            .ok_or(ScenarioError::TooManyEvents)?;
        if usize::try_from(total).map_or(true, |total| total > MAX_EVENTS) {
            return Err(ScenarioError::TooManyEvents);
        }
        if self.duration_ms == 0
            || self
                .burst
                .as_ref()
                .is_some_and(|burst| burst.window_ms > self.duration_ms)
        {
            return Err(ScenarioError::Duration);
        }
        let ratios = u32::from(self.correct_permille)
            + u32::from(self.spam_permille)
            + u32::from(self.duplicate_permille);
        if ratios > 1000 {
            return Err(ScenarioError::Ratios);
        }
        let wrong_needed = ratios < 1000;
        if (self.correct_permille > 0 && self.correct_answers.is_empty())
            || (wrong_needed && self.wrong_answers.is_empty())
        {
            return Err(ScenarioError::MissingAnswers);
        }
        if self
            .correct_answers
            .iter()
            .chain(&self.wrong_answers)
            .any(|answer| !(1..=MAX_TEXT_CHARS).contains(&answer.chars().count()))
        {
            return Err(ScenarioError::AnswerTooLong);
        }
        Ok(total)
    }
}

/// Cùng `Scenario` (gồm seed) luôn sinh cùng timeline.
pub fn generate(scenario: &Scenario) -> Result<Vec<TimedEvent>, ScenarioError> {
    let total = scenario.validate()?;
    let mut rng = SeededRng::new(scenario.seed);
    let mut offsets: Vec<u64> = (0..scenario.comments)
        .map(|_| rng.below(scenario.duration_ms))
        .collect();
    if let Some(burst) = &scenario.burst {
        let start = scenario.duration_ms - burst.window_ms;
        offsets.extend((0..burst.comments).map(|_| start + rng.below(burst.window_ms.max(1))));
    }
    offsets.sort_unstable();
    let mut events: Vec<TimedEvent> = Vec::with_capacity(usize::try_from(total).unwrap_or(0));
    for (sequence, offset_ms) in offsets.into_iter().enumerate() {
        if !events.is_empty() && rng.chance(scenario.duplicate_permille) {
            let index = usize::try_from(rng.below(events.len() as u64)).unwrap_or(0);
            if let Some(original) = events.get(index) {
                let event = original.event.clone();
                events.push(TimedEvent { offset_ms, event });
                continue;
            }
        }
        let roll = rng.below(1000);
        let kind = if roll < u64::from(scenario.correct_permille) {
            Kind::Correct
        } else if roll < u64::from(scenario.correct_permille) + u64::from(scenario.spam_permille) {
            Kind::Spam
        } else {
            Kind::Wrong
        };
        let text = text_for(kind, scenario, &mut rng, sequence);
        let user = rng.below(u64::from(scenario.users));
        events.push(TimedEvent {
            offset_ms,
            event: comment(scenario, sequence, user, &text, offset_ms),
        });
    }
    Ok(events)
}

fn text_for(kind: Kind, scenario: &Scenario, rng: &mut SeededRng, sequence: usize) -> String {
    match kind {
        // Biến thể hoa/thường và khoảng trắng: Domain normalizer phải chấm đúng.
        Kind::Correct => {
            let answer = rng
                .pick(&scenario.correct_answers)
                .cloned()
                .unwrap_or_default();
            match rng.below(3) {
                0 => answer.to_lowercase(),
                1 => format!("  {answer} "),
                _ => answer,
            }
        }
        Kind::Wrong => rng
            .pick(&scenario.wrong_answers)
            .cloned()
            .unwrap_or_default(),
        Kind::Spam => format!("spam {sequence} 🔥🔥🔥 follow https://example.invalid/{sequence}"),
    }
}

fn comment(scenario: &Scenario, sequence: usize, user: u64, text: &str, offset_ms: u64) -> Value {
    json!({
        "schema_version": 1,
        "event_id": format!("sim-{}-{sequence:06}", scenario.seed),
        "platform": scenario.platform,
        "room_id": scenario.room_id,
        "event_type": "comment",
        "user": {
            "platform_user_id": format!("sim-user-{user:05}"),
            "display_name": format!("Viewer {user}"),
        },
        "content": {"text": text},
        "occurred_at": PLACEHOLDER_OCCURRED_AT,
        "local_received_at_monotonic_ms": offset_ms,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scenario(seed: u64) -> Scenario {
        Scenario {
            seed,
            platform: default_platform(),
            room_id: default_room(),
            users: 50,
            comments: 200,
            duration_ms: 10_000,
            correct_answers: vec!["LIGHTER".into()],
            wrong_answers: vec!["MATCH".into(), "FIRE".into()],
            correct_permille: 300,
            spam_permille: 100,
            duplicate_permille: 50,
            burst: Some(Burst {
                comments: 1000,
                window_ms: 2000,
            }),
        }
    }

    #[test]
    fn same_seed_same_events_different_seed_differs() -> Result<(), ScenarioError> {
        let first = generate(&scenario(7))?;
        assert_eq!(first, generate(&scenario(7))?);
        assert_ne!(first, generate(&scenario(8))?);
        Ok(())
    }

    #[test]
    fn burst_lands_at_the_end_with_all_kinds_and_sorted_offsets() -> Result<(), ScenarioError> {
        let events = generate(&scenario(1))?;
        assert_eq!(events.len(), 1200);
        assert!(
            events
                .windows(2)
                .all(|pair| pair[0].offset_ms <= pair[1].offset_ms)
        );
        let in_burst = events.iter().filter(|e| e.offset_ms >= 8000).count();
        assert!(in_burst >= 1000, "{in_burst}");
        let texts: Vec<&str> = events
            .iter()
            .filter_map(|e| e.event["content"]["text"].as_str())
            .collect();
        assert!(
            texts
                .iter()
                .any(|t| t.trim().eq_ignore_ascii_case("lighter"))
        );
        assert!(texts.iter().any(|t| *t == "MATCH" || *t == "FIRE"));
        assert!(texts.iter().any(|t| t.starts_with("spam ")));
        let mut ids: Vec<&str> = events
            .iter()
            .filter_map(|e| e.event["event_id"].as_str())
            .collect();
        let total = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert!(ids.len() < total, "duplicates must reuse event_id");
        Ok(())
    }

    #[test]
    fn invalid_scenarios_are_rejected() {
        let mut bad = scenario(1);
        bad.users = 0;
        assert_eq!(generate(&bad).err(), Some(ScenarioError::Users));
        let mut bad = scenario(1);
        bad.correct_permille = 900;
        assert_eq!(generate(&bad).err(), Some(ScenarioError::Ratios));
        let mut bad = scenario(1);
        bad.correct_answers.clear();
        assert_eq!(generate(&bad).err(), Some(ScenarioError::MissingAnswers));
        let mut bad = scenario(1);
        bad.burst = Some(Burst {
            comments: 1,
            window_ms: 20_000,
        });
        assert_eq!(generate(&bad).err(), Some(ScenarioError::Duration));
        let mut bad = scenario(1);
        bad.comments = 100_000;
        assert_eq!(generate(&bad).err(), Some(ScenarioError::TooManyEvents));
    }
}
