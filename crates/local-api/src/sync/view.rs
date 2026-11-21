//! Dựng entity hiển thị theo `shared/game-view.v1` từ state Engine đã quyết định.
//! Không tính điểm hay deadline: chỉ ghép allowlist của Engine/Domain (đã serialize đúng contract).
use live_quiz_domain::{
    Leaderboard, QuestionType, RoundState, leaderboard::MAX_LEADERBOARD_ENTRIES,
};
use live_quiz_game_engine::{SessionEngine, SessionStore, rounds::RoundView};
use serde_json::{Map, Value, json};
use std::fmt;

/// Các entity thay thế nguyên khối trong snapshot/delta.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct GameView {
    pub(crate) session: Value,
    pub(crate) round: Value,
    pub(crate) leaderboard: Value,
    pub(crate) voice: Value,
}
impl GameView {
    pub(crate) fn empty() -> Self {
        Self {
            session: Value::Null,
            round: Value::Null,
            leaderboard: json!({"entries": [], "ranked_participants_count": 0}),
            voice: voice_json(),
        }
    }
}

#[derive(Debug)]
pub(crate) enum ViewError {
    Leaderboard(String),
    Encode(serde_json::Error),
}
impl fmt::Display for ViewError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Leaderboard(reason) => write!(f, "build leaderboard view: {reason}"),
            Self::Encode(source) => write!(f, "encode game view: {source}"),
        }
    }
}
impl std::error::Error for ViewError {}
impl From<serde_json::Error> for ViewError {
    fn from(source: serde_json::Error) -> Self {
        Self::Encode(source)
    }
}

/// `voice`: entity do Voice Runtime dựng (10.04b); `None` khi voice tắt.
pub(crate) fn build_view<S: SessionStore>(
    engine: &SessionEngine<S>,
    countdown_ms: u64,
    voice: Option<Value>,
) -> Result<GameView, ViewError> {
    let voice = voice.unwrap_or_else(voice_json);
    let Some(snapshot) = engine.snapshot() else {
        return Ok(GameView {
            voice,
            ..GameView::empty()
        });
    };
    let board = Leaderboard::restore(snapshot.leaderboard().clone())
        .map_err(|error| ViewError::Leaderboard(error.to_string()))?;
    let top = board
        .top(MAX_LEADERBOARD_ENTRIES)
        .map_err(|error| ViewError::Leaderboard(error.to_string()))?;
    let pack = snapshot.game_pack();
    let session = json!({
        "session_id": snapshot.session_id().as_str(),
        "session_state": snapshot.state().as_str(),
        "game_pack": {
            "game_pack_id": pack.game_pack_id().as_str(),
            "game_pack_version": pack.version().as_str(),
            "title": pack.title(),
        },
        // Vòng đã chốt điểm; vòng skip không tính.
        "completed_rounds_count": snapshot.leaderboard().applied_round_ids.len(),
        "total_questions_count": pack.total_questions_count(),
    });
    // Session kết thúc hoặc vòng cần recovery: không hiển thị vòng (contract yêu cầu round null).
    let round = match engine.round_view() {
        Ok(Some(view)) if !snapshot.state().is_terminal() => round_json(&view, countdown_ms)?,
        Ok(_) | Err(_) => Value::Null,
    };
    Ok(GameView {
        session,
        round,
        leaderboard: serde_json::to_value(top)?,
        voice,
    })
}

/// Voice tắt: không có job và không có nhãn giọng AI.
fn voice_json() -> Value {
    json!({"is_ai_voice_enabled": false, "current_job": null})
}

fn round_json(view: &RoundView, countdown_ms: u64) -> Result<Value, ViewError> {
    let question = &view.question;
    let mut question_json = Map::new();
    question_json.insert("question_id".into(), json!(question.question_id.as_str()));
    question_json.insert(
        "question_type".into(),
        serde_json::to_value(question.question_type)?,
    );
    question_json.insert("prompt".into(), json!(question.prompt));
    if let Some(topic) = &question.topic {
        question_json.insert("topic".into(), json!(topic));
    }
    if let Some(pattern) = &question.display_pattern {
        question_json.insert("display_pattern".into(), json!(pattern));
    }
    if question.question_type == QuestionType::MultipleChoice {
        question_json.insert("choices".into(), serde_json::to_value(&question.choices)?);
    }
    if let Some(asset) = &question.image_asset_id {
        question_json.insert("image_asset_id".into(), json!(asset.as_str()));
    }
    let timer = match (view.round_state, view.timer_deadline) {
        (RoundState::Countdown, Some(deadline)) => json!({
            "phase": "countdown",
            "starts_at_monotonic_ms": deadline.get().saturating_sub(countdown_ms),
            "ends_at_monotonic_ms": deadline.get(),
        }),
        (RoundState::AcceptingAnswers, Some(deadline)) => json!({
            "phase": "accepting_answers",
            "starts_at_monotonic_ms": deadline.get().saturating_sub(question.duration_ms.get()),
            "ends_at_monotonic_ms": deadline.get(),
        }),
        _ => Value::Null,
    };
    // Trước khi công bố chỉ biết số answer đã nhận; số người đúng không được lộ sớm.
    let answer_stats = match &view.result {
        Some(result) => {
            let counts = result.counts();
            json!({
                "unique_participants_count": counts.unique_participants_count.get(),
                "accepted_comment_count": counts.accepted_comment_count.get(),
                "correct_users_count": counts.correct_users_count.get(),
            })
        }
        None => json!({
            "unique_participants_count": 0,
            "accepted_comment_count": view.buffered_answers,
            "correct_users_count": 0,
        }),
    };
    let mut round = Map::new();
    round.insert("round_id".into(), json!(view.round_id.as_str()));
    round.insert("round_number".into(), json!(view.round_number));
    round.insert(
        "round_state".into(),
        serde_json::to_value(view.round_state)?,
    );
    round.insert("question".into(), Value::Object(question_json));
    round.insert("timer".into(), timer);
    round.insert("answer_stats".into(), answer_stats);
    if let Some(result) = &view.result {
        round.insert("result".into(), serde_json::to_value(result)?);
    }
    Ok(Value::Object(round))
}

/// Hiệu ứng một lần suy ra từ chuyển state; `effect_id` cố định theo vòng để client dedup.
pub(crate) fn derive_effects(before: &GameView, after: &GameView) -> Vec<Value> {
    let Some(round_id) = after.round.get("round_id").and_then(Value::as_str) else {
        return Vec::new();
    };
    let same_round = before.round.get("round_id").and_then(Value::as_str) == Some(round_id);
    let state = |view: &GameView| {
        view.round
            .get("round_state")
            .and_then(Value::as_str)
            .map(str::to_owned)
    };
    let (previous, current) = (
        state(before).filter(|_| same_round),
        state(after).unwrap_or_default(),
    );
    let revealed = |state: &str| matches!(state, "announcing" | "showing_result");
    let mut effects = Vec::new();
    if current == "countdown" && previous.as_deref() != Some("countdown") {
        effects.push(effect(round_id, "round_started", None));
    }
    if previous.as_deref() == Some("accepting_answers") && current != "accepting_answers" {
        effects.push(effect(round_id, "time_up", None));
    }
    if revealed(&current) && !previous.as_deref().is_some_and(revealed) {
        if let Some(participant) = after
            .round
            .pointer("/result/winner/participant")
            .filter(|winner| !winner.is_null())
        {
            effects.push(effect(
                round_id,
                "winner_revealed",
                Some(participant.clone()),
            ));
        }
    }
    effects
}

fn effect(round_id: &str, effect_type: &str, participant: Option<Value>) -> Value {
    let mut effect = Map::new();
    effect.insert(
        "effect_id".into(),
        json!(format!("{round_id}:{effect_type}")),
    );
    effect.insert("effect_type".into(), json!(effect_type));
    effect.insert("round_id".into(), json!(round_id));
    if let Some(participant) = participant {
        effect.insert("participant".into(), participant);
    }
    Value::Object(effect)
}
