//! Boundary `game-command` v1 → typed command, và typed result → `game-command-result` v1.
use crate::json::present;
use live_quiz_connector_core::UtcTimestamp;
use live_quiz_domain::{
    QuestionId, RoundId, RoundState, SessionId, ValidationError, ids::MAX_ID_CHARS,
};
use live_quiz_game_engine::{
    AbortReason, CommandId, GamePackId, PackVersion, SessionState, SessionTime, SessionTransition,
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

pub(crate) const MAX_COMMAND_BYTES: usize = 16 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct GameState {
    pub(crate) session_state: SessionState,
    pub(crate) round_state: RoundState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RoundAction {
    Start,
    Close,
    Skip,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum VoiceAction {
    Replay,
    Cancel,
}

/// Nội dung nghiệp vụ của command. `issued_at`/`actor` chỉ audit nên không nằm trong fingerprint.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum CommandAction {
    StartSession {
        game_pack_id: GamePackId,
        game_pack_version: PackVersion,
    },
    Session {
        session_id: SessionId,
        transition: SessionTransition,
    },
    PrepareRound {
        session_id: SessionId,
        question_id: Option<QuestionId>,
    },
    Round {
        session_id: SessionId,
        round_id: RoundId,
        action: RoundAction,
    },
    Voice {
        session_id: SessionId,
        round_id: RoundId,
        action: VoiceAction,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ParsedCommand {
    pub(crate) command_id: CommandId,
    pub(crate) expected_state: Option<GameState>,
    pub(crate) action: CommandAction,
}

/// Lỗi parse. `Unidentifiable` không có command_id hợp lệ nên không thể trả result (HTTP 400).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ParseError {
    Unidentifiable,
    Rejected {
        command_id: CommandId,
        code: ErrorCode,
    },
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum WireType {
    StartSession,
    PauseSession,
    ResumeSession,
    CompleteSession,
    AbortSession,
    PrepareRound,
    StartRound,
    CloseRound,
    SkipRound,
    ReplayVoice,
    CancelVoice,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum WireRole {
    Control,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WireActor {
    #[allow(dead_code)] // chỉ có một role; parse để từ chối role khác.
    role: WireRole,
    client_id: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WireCommand {
    schema_version: u64,
    #[allow(dead_code)] // đã đọc/validate từ JSON value trước; khai báo để deny_unknown_fields.
    command_id: String,
    command_type: WireType,
    #[serde(default, deserialize_with = "present")]
    session_id: Option<String>,
    #[serde(default, deserialize_with = "present")]
    expected_state: Option<GameState>,
    actor: WireActor,
    issued_at: String,
    payload: Map<String, Value>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StartPayload {
    game_pack_id: String,
    game_pack_version: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EmptyPayload {}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AbortPayload {
    reason_code: AbortReason,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PreparePayload {
    #[serde(default, deserialize_with = "present")]
    question_id: Option<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RoundTargetPayload {
    round_id: String,
}

pub(crate) fn parse_command(body: &[u8]) -> Result<ParsedCommand, ParseError> {
    let value: Value = serde_json::from_slice(body).map_err(|_| ParseError::Unidentifiable)?;
    let command_id = value
        .get("command_id")
        .and_then(Value::as_str)
        .and_then(|id| CommandId::new(id).ok())
        .ok_or(ParseError::Unidentifiable)?;
    let reject = |code| ParseError::Rejected {
        command_id: command_id.clone(),
        code,
    };
    if value
        .get("schema_version")
        .is_some_and(|version| version != &Value::from(1))
    {
        return Err(reject(ErrorCode::UnsupportedSchemaVersion));
    }
    let wire: WireCommand =
        serde_json::from_value(value).map_err(|_| reject(ErrorCode::InvalidCommand))?;
    typed(wire, &command_id).map_err(|_| reject(ErrorCode::InvalidCommand))
}

fn typed(wire: WireCommand, command_id: &CommandId) -> Result<ParsedCommand, Invalid> {
    // command_id đã được đọc và validate từ cùng body trước khi parse typed.
    let client_id_chars = wire.actor.client_id.chars().count();
    if wire.schema_version != 1 || !(1..=MAX_ID_CHARS).contains(&client_id_chars) {
        return Err(Invalid);
    }
    UtcTimestamp::parse(wire.issued_at)?;
    let payload = Value::Object(wire.payload);
    let action = match wire.command_type {
        WireType::StartSession => {
            if wire.session_id.is_some() || wire.expected_state.is_some() {
                return Err(Invalid);
            }
            let start: StartPayload = serde_json::from_value(payload)?;
            CommandAction::StartSession {
                game_pack_id: GamePackId::new(start.game_pack_id)?,
                game_pack_version: PackVersion::new(start.game_pack_version)?,
            }
        }
        command_type => {
            let session_id = SessionId::new(wire.session_id.ok_or(Invalid)?)?;
            session_action(command_type, session_id, payload)?
        }
    };
    Ok(ParsedCommand {
        command_id: command_id.clone(),
        expected_state: wire.expected_state,
        action,
    })
}

fn session_action(
    command_type: WireType,
    session_id: SessionId,
    payload: Value,
) -> Result<CommandAction, Invalid> {
    let transition = |transition| {
        let EmptyPayload {} = serde_json::from_value(payload.clone())?;
        Ok::<_, Invalid>(CommandAction::Session {
            session_id: session_id.clone(),
            transition,
        })
    };
    let round = |round_action: Result<RoundAction, VoiceAction>| {
        let target: RoundTargetPayload = serde_json::from_value(payload.clone())?;
        let round_id = RoundId::new(target.round_id)?;
        Ok::<_, Invalid>(match round_action {
            Ok(action) => CommandAction::Round {
                session_id: session_id.clone(),
                round_id,
                action,
            },
            Err(action) => CommandAction::Voice {
                session_id: session_id.clone(),
                round_id,
                action,
            },
        })
    };
    match command_type {
        WireType::StartSession => Err(Invalid),
        WireType::PauseSession => transition(SessionTransition::Pause),
        WireType::ResumeSession => transition(SessionTransition::Resume),
        WireType::CompleteSession => transition(SessionTransition::Complete),
        WireType::AbortSession => {
            let abort: AbortPayload = serde_json::from_value(payload)?;
            Ok(CommandAction::Session {
                session_id,
                transition: SessionTransition::Abort {
                    reason_code: abort.reason_code,
                },
            })
        }
        WireType::PrepareRound => {
            let prepare: PreparePayload = serde_json::from_value(payload)?;
            Ok(CommandAction::PrepareRound {
                session_id,
                question_id: prepare.question_id.map(QuestionId::new).transpose()?,
            })
        }
        WireType::StartRound => round(Ok(RoundAction::Start)),
        WireType::CloseRound => round(Ok(RoundAction::Close)),
        WireType::SkipRound => round(Ok(RoundAction::Skip)),
        WireType::ReplayVoice => round(Err(VoiceAction::Replay)),
        WireType::CancelVoice => round(Err(VoiceAction::Cancel)),
    }
}

/// Lỗi validation nội bộ; mọi nguyên nhân đều thành `invalid_command` (không lộ chi tiết).
struct Invalid;
impl From<ValidationError> for Invalid {
    fn from(_: ValidationError) -> Self {
        Self
    }
}
impl From<serde_json::Error> for Invalid {
    fn from(_: serde_json::Error) -> Self {
        Self
    }
}

/// Error code ổn định của contract; category suy ra từ code nên không thể lệch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ErrorCode {
    InvalidCommand,
    UnsupportedSchemaVersion,
    InvalidTransition,
    ExpectedStateMismatch,
    SessionAlreadyActive,
    SessionNotFound,
    RoundMismatch,
    QuestionNotFound,
    NoRemainingQuestions,
    CommandIdConflict,
    GamePackUnavailable,
    VoiceUnavailable,
    CommandTimeout,
    InternalError,
}
impl ErrorCode {
    pub(crate) fn code(self) -> &'static str {
        match self {
            Self::InvalidCommand => "invalid_command",
            Self::UnsupportedSchemaVersion => "unsupported_schema_version",
            Self::InvalidTransition => "invalid_transition",
            Self::ExpectedStateMismatch => "expected_state_mismatch",
            Self::SessionAlreadyActive => "session_already_active",
            Self::SessionNotFound => "session_not_found",
            Self::RoundMismatch => "round_mismatch",
            Self::QuestionNotFound => "question_not_found",
            Self::NoRemainingQuestions => "no_remaining_questions",
            Self::CommandIdConflict => "command_id_conflict",
            Self::GamePackUnavailable => "game_pack_unavailable",
            Self::VoiceUnavailable => "voice_unavailable",
            Self::CommandTimeout => "command_timeout",
            Self::InternalError => "internal_error",
        }
    }
    pub(crate) fn category(self) -> &'static str {
        match self {
            Self::InvalidCommand | Self::UnsupportedSchemaVersion => "validation",
            Self::InvalidTransition
            | Self::ExpectedStateMismatch
            | Self::SessionAlreadyActive
            | Self::SessionNotFound
            | Self::RoundMismatch
            | Self::QuestionNotFound
            | Self::NoRemainingQuestions
            | Self::CommandIdConflict => "conflict",
            Self::GamePackUnavailable | Self::VoiceUnavailable => "unavailable",
            Self::CommandTimeout => "timeout",
            Self::InternalError => "internal",
        }
    }
    /// Rejection có thể cache để retry trả cùng kết quả. Lỗi tạm thời (internal/timeout) và
    /// lỗi validation (chưa tới Engine) không cache, retry được xử lý lại.
    pub(crate) fn is_cacheable(self) -> bool {
        !matches!(
            self,
            Self::InternalError
                | Self::CommandTimeout
                | Self::InvalidCommand
                | Self::UnsupportedSchemaVersion
                | Self::CommandIdConflict
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CommandEffect {
    pub(crate) session_id: SessionId,
    pub(crate) round_id: Option<RoundId>,
    pub(crate) resulting_state: GameState,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum CommandOutcome {
    Accepted(CommandEffect),
    Rejected {
        code: ErrorCode,
        actual_state: Option<GameState>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CommandResult {
    pub(crate) command_id: CommandId,
    pub(crate) processed_at: SessionTime,
    pub(crate) outcome: CommandOutcome,
}
impl CommandResult {
    pub(crate) fn rejected(
        command_id: CommandId,
        processed_at: SessionTime,
        code: ErrorCode,
    ) -> Self {
        Self {
            command_id,
            processed_at,
            outcome: CommandOutcome::Rejected {
                code,
                actual_state: None,
            },
        }
    }

    /// `duplicate = true` trả lại kết quả gốc với `original_outcome`, không transition mới.
    pub(crate) fn to_json(&self, duplicate: bool) -> Value {
        let mut result = Map::new();
        result.insert("schema_version".into(), Value::from(1));
        result.insert("command_id".into(), Value::from(self.command_id.as_str()));
        let (outcome, detail_key, detail) = match &self.outcome {
            CommandOutcome::Accepted(effect) => ("accepted", "effect", effect_json(effect)),
            CommandOutcome::Rejected { code, actual_state } => (
                "rejected",
                "error",
                error_json(*code, actual_state.as_ref()),
            ),
        };
        if duplicate {
            result.insert("outcome".into(), Value::from("duplicate"));
            result.insert("original_outcome".into(), Value::from(outcome));
        } else {
            result.insert("outcome".into(), Value::from(outcome));
        }
        result.insert(
            "processed_at".into(),
            Value::from(utc_millis(self.processed_at.unix_millis())),
        );
        result.insert(detail_key.into(), detail);
        Value::Object(result)
    }
}

fn state_json(state: &GameState) -> Value {
    serde_json::to_value(state).unwrap_or(Value::Null)
}

fn effect_json(effect: &CommandEffect) -> Value {
    let mut object = Map::new();
    object.insert("session_id".into(), Value::from(effect.session_id.as_str()));
    if let Some(round_id) = &effect.round_id {
        object.insert("round_id".into(), Value::from(round_id.as_str()));
    }
    object.insert(
        "resulting_state".into(),
        state_json(&effect.resulting_state),
    );
    Value::Object(object)
}

fn error_json(code: ErrorCode, actual_state: Option<&GameState>) -> Value {
    let mut object = Map::new();
    object.insert("code".into(), Value::from(code.code()));
    object.insert("category".into(), Value::from(code.category()));
    if let Some(state) = actual_state {
        object.insert("actual_state".into(), state_json(state));
    }
    Value::Object(object)
}

/// `YYYY-MM-DDTHH:MM:SS.mmmZ` từ Unix milliseconds (proleptic Gregorian, UTC).
pub(crate) fn utc_millis(unix_millis: u64) -> String {
    let days = unix_millis / 86_400_000;
    let millis_of_day = unix_millis % 86_400_000;
    let (year, month, day) = civil_from_days(days);
    let seconds = millis_of_day / 1000;
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:03}Z",
        seconds / 3600,
        seconds / 60 % 60,
        seconds % 60,
        millis_of_day % 1000
    )
}

/// Thuật toán civil_from_days của Howard Hinnant cho ngày kể từ 1970-01-01 (không âm).
fn civil_from_days(days: u64) -> (u64, u64, u64) {
    let z = days + 719_468;
    let era = z / 146_097;
    let day_of_era = z % 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let mp = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = year_of_era + era * 400 + u64::from(month <= 2);
    (year, month, day)
}
