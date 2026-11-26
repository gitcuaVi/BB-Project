import assert from "node:assert/strict";
import { it } from "node:test";
import { parseContract, validateVoiceMuteCommand, validateVoiceMuteState, validateVoiceMuteResult, type VoiceMuteCommand, type VoiceMuteState, type VoiceMuteResult } from "../src/index.ts";

it("generated voice mute validators enforce runtime/revision scope and rejection shape", () => {
  const state: VoiceMuteState = { schema_version: 1, runtime_id: "runtime-1", revision: 2, is_muted: true };
  const command: VoiceMuteCommand = { schema_version: 1, command_id: "unmute", runtime_id: state.runtime_id, expected_revision: state.revision, is_muted: false };
  const result: VoiceMuteResult = { schema_version: 1, command_id: command.command_id, outcome: "rejected", state, error_code: "revision_mismatch" };
  assert.ok(parseContract<VoiceMuteCommand>(validateVoiceMuteCommand, command).ok);
  assert.ok(parseContract<VoiceMuteState>(validateVoiceMuteState, state).ok);
  assert.ok(parseContract<VoiceMuteResult>(validateVoiceMuteResult, result).ok);
  assert.equal(validateVoiceMuteCommand({ ...command, expected_revision: -1 }), false);
  assert.equal(validateVoiceMuteState({ ...state, is_muted: null }), false);
  assert.equal(validateVoiceMuteResult({ ...result, outcome: "accepted" }), false);
  const { error_code: _code, ...missingCode } = result;
  assert.equal(validateVoiceMuteResult(missingCode), false);
});
