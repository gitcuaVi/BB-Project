//! Runtime-scoped mute receipts. No game transitions or I/O live in this controller.
use live_quiz_domain::ids::ClockEpochId;
use live_quiz_game_engine::CommandId;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

const MAX_REVISION: u64 = 9_007_199_254_740_991;
const RECEIPT_CAPACITY: usize = 256;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct MuteCommand {
    #[serde(deserialize_with = "schema_version")]
    schema_version: u8,
    command_id: CommandId,
    runtime_id: ClockEpochId,
    #[serde(deserialize_with = "revision")]
    expected_revision: u64,
    is_muted: bool,
}

fn schema_version<'de, D: serde::Deserializer<'de>>(decoder: D) -> Result<u8, D::Error> {
    if revision(decoder)? == 1 {
        Ok(1)
    } else {
        Err(serde::de::Error::custom("unsupported schema version"))
    }
}

// JSON Schema integer includes numeric spellings such as 1.0. Never accept fractions or
// values outside the exact JavaScript integer range used by the control UI.
fn revision<'de, D: serde::Deserializer<'de>>(decoder: D) -> Result<u64, D::Error> {
    let number = serde_json::Number::deserialize(decoder)?;
    if let Some(value) = number.as_u64().filter(|value| *value <= MAX_REVISION) {
        return Ok(value);
    }
    if let Some(value) = number
        .as_f64()
        .filter(|value| value.fract() == 0.0 && *value >= 0.0 && *value <= MAX_REVISION as f64)
    {
        return Ok(value as u64);
    }
    Err(serde::de::Error::custom(
        "revision must be a nonnegative safe integer",
    ))
}

#[derive(Debug)]
pub(crate) struct InvalidMuteCommand;
impl MuteCommand {
    pub(crate) fn parse(bytes: &[u8]) -> Result<Self, InvalidMuteCommand> {
        let command: Self = serde_json::from_slice(bytes).map_err(|_| InvalidMuteCommand)?;
        if command.schema_version != 1 {
            return Err(InvalidMuteCommand);
        }
        Ok(command)
    }
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct MuteState {
    schema_version: u8,
    runtime_id: ClockEpochId,
    revision: u64,
    pub(crate) is_muted: bool,
}

impl MuteState {
    pub(crate) fn revision(&self) -> u64 {
        self.revision
    }
}

impl MuteResult {
    pub(crate) fn is_accepted(&self) -> bool {
        matches!(self.outcome, Outcome::Accepted | Outcome::Duplicate)
    }
}
#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
enum Outcome {
    Accepted,
    Duplicate,
    Rejected,
}
#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
enum MuteError {
    RuntimeMismatch,
    RevisionMismatch,
    CommandIdConflict,
    RevisionExhausted,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct MuteResult {
    schema_version: u8,
    command_id: CommandId,
    outcome: Outcome,
    state: MuteState,
    #[serde(skip_serializing_if = "Option::is_none")]
    error_code: Option<MuteError>,
}

#[derive(Debug)]
pub(crate) struct MuteControl {
    state: MuteState,
    receipts: VecDeque<(MuteCommand, MuteResult)>,
}
impl MuteControl {
    pub(crate) fn new(runtime_id: ClockEpochId) -> Self {
        Self {
            state: MuteState {
                schema_version: 1,
                runtime_id,
                revision: 0,
                is_muted: false,
            },
            receipts: VecDeque::new(),
        }
    }
    pub(crate) fn state(&self) -> MuteState {
        self.state.clone()
    }
    /// Lệnh native của Studio: cùng receipt/revision guard với HTTP, runtime ID lấy từ worker.
    pub(crate) fn native_command(
        &self,
        command_id: CommandId,
        expected_revision: u64,
        is_muted: bool,
    ) -> MuteCommand {
        MuteCommand {
            schema_version: 1,
            command_id,
            runtime_id: self.state.runtime_id.clone(),
            expected_revision,
            is_muted,
        }
    }
    pub(crate) fn is_muted(&self) -> bool {
        self.state.is_muted
    }
    pub(crate) fn apply(&mut self, command: MuteCommand) -> MuteResult {
        let reject = |error_code| MuteResult {
            schema_version: 1,
            command_id: command.command_id.clone(),
            outcome: Outcome::Rejected,
            state: self.state.clone(),
            error_code: Some(error_code),
        };
        if command.runtime_id != self.state.runtime_id {
            return reject(MuteError::RuntimeMismatch);
        }
        if let Some((original, receipt)) = self
            .receipts
            .iter()
            .find(|(original, _)| original.command_id == command.command_id)
        {
            return if original == &command {
                MuteResult {
                    outcome: Outcome::Duplicate,
                    ..receipt.clone()
                }
            } else {
                reject(MuteError::CommandIdConflict)
            };
        }
        if command.expected_revision != self.state.revision {
            return reject(MuteError::RevisionMismatch);
        }
        if self.state.revision == MAX_REVISION {
            return reject(MuteError::RevisionExhausted);
        }
        self.state.revision += 1;
        self.state.is_muted = command.is_muted;
        let result = MuteResult {
            schema_version: 1,
            command_id: command.command_id.clone(),
            outcome: Outcome::Accepted,
            state: self.state.clone(),
            error_code: None,
        };
        self.receipts.push_back((command, result.clone()));
        if self.receipts.len() > RECEIPT_CAPACITY {
            self.receipts.pop_front();
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};
    fn command(
        id: &str,
        expected: u64,
        muted: bool,
    ) -> Result<MuteCommand, Box<dyn std::error::Error>> {
        Ok(MuteCommand {
            schema_version: 1,
            command_id: CommandId::new(id)?,
            runtime_id: ClockEpochId::new("runtime-1")?,
            expected_revision: expected,
            is_muted: muted,
        })
    }
    fn control() -> Result<MuteControl, Box<dyn std::error::Error>> {
        Ok(MuteControl::new(ClockEpochId::new("runtime-1")?))
    }
    fn serialized(result: MuteResult) -> Result<Value, serde_json::Error> {
        serde_json::to_value(result)
    }

    #[test]
    fn duplicate_receipt_never_overwrites_newer_mute_and_conflicts_do_not_change_state()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut controller = control()?;
        let unmute = command("unmute", 0, false)?;
        controller.apply(unmute.clone());
        controller.apply(command("mute", 1, true)?);
        let duplicate = serialized(controller.apply(unmute.clone()))?;
        assert_eq!(duplicate["outcome"], "duplicate");
        assert_eq!(duplicate["state"]["revision"], 1);
        assert!(controller.state().is_muted);
        assert_eq!(
            serialized(controller.apply(command("unmute", 2, false)?))?["error_code"],
            "command_id_conflict"
        );
        assert_eq!(
            serialized(controller.apply(command("stale", 0, false)?))?["error_code"],
            "revision_mismatch"
        );
        let mut wrong_runtime = command("other", 2, false)?;
        wrong_runtime.runtime_id = ClockEpochId::new("runtime-2")?;
        assert_eq!(
            serialized(controller.apply(wrong_runtime))?["error_code"],
            "runtime_mismatch"
        );
        assert!(controller.state().is_muted);
        Ok(())
    }
    #[test]
    fn evicted_commands_remain_stale_and_revision_exhaustion_never_wraps()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut controller = control()?;
        let old = command("old-unmute", 0, false)?;
        controller.apply(old.clone());
        for index in 1..=RECEIPT_CAPACITY + 1 {
            controller.apply(command(&format!("mute-{index}"), index as u64, true)?);
        }
        assert_eq!(
            serialized(controller.apply(old))?["error_code"],
            "revision_mismatch"
        );
        assert!(controller.state().is_muted);
        controller.state.revision = MAX_REVISION;
        assert_eq!(
            serialized(controller.apply(command("overflow", MAX_REVISION, false)?))?["error_code"],
            "revision_exhausted"
        );
        assert_eq!(controller.state().revision, MAX_REVISION);
        Ok(())
    }
    #[test]
    fn boundary_matches_all_command_fixtures_and_accepts_json_integer_spellings()
    -> Result<(), Box<dyn std::error::Error>> {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../contracts/fixtures/voice-mute-command");
        for folder in ["valid", "invalid"] {
            for entry in std::fs::read_dir(root.join(folder))? {
                let fixture: Value = serde_json::from_slice(&std::fs::read(entry?.path())?)?;
                assert_eq!(
                    MuteCommand::parse(&serde_json::to_vec(&fixture["message"])?).is_ok(),
                    folder == "valid",
                    "{fixture}"
                );
            }
        }
        let mut value = json!({"schema_version":1,"command_id":"integer","runtime_id":"runtime-1","expected_revision":1.0,"is_muted":true});
        assert!(MuteCommand::parse(&serde_json::to_vec(&value)?).is_ok());
        value["schema_version"] = json!(1.0);
        assert!(MuteCommand::parse(&serde_json::to_vec(&value)?).is_ok());
        for revision in [
            json!(1.5),
            json!(-1),
            json!(9007199254740992_u64),
            Value::Null,
        ] {
            value["expected_revision"] = revision;
            assert!(MuteCommand::parse(&serde_json::to_vec(&value)?).is_err());
        }
        Ok(())
    }
}
