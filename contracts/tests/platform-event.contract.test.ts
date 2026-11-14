import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { compileSchema, loadSchemas } from "./contract-registry.ts";

const schema = loadSchemas().find((candidate) => candidate.name === "platform-event");
assert.ok(schema, "platform-event schema must exist");
const validate = compileSchema(schema);

const TEXT_MAX_LENGTH = 500;
const DISPLAY_NAME_MAX_LENGTH = 128;
const OPAQUE_ID_MAX_LENGTH = 256;

function commentEvent(overrides: { text?: string; displayName?: string; eventId?: string } = {}) {
  return {
    schema_version: 1,
    event_id: overrides.eventId ?? "sim-msg-boundary",
    platform: "simulator",
    room_id: "sim-room-1",
    event_type: "comment",
    user: { platform_user_id: "sim-user-boundary", display_name: overrides.displayName ?? "Boundary" },
    content: { text: overrides.text ?? "lighter" },
    occurred_at: "2026-11-14T12:00:00.000Z",
    local_received_at_monotonic_ms: 1,
  };
}

describe("platform-event v1 boundaries", () => {
  it("accepts comment text at max length and rejects one character more", () => {
    assert.equal(validate(commentEvent({ text: "a".repeat(TEXT_MAX_LENGTH) })), true);
    assert.equal(validate(commentEvent({ text: "a".repeat(TEXT_MAX_LENGTH + 1) })), false);
  });

  it("counts length in code points so emoji text is not rejected early", () => {
    assert.equal(validate(commentEvent({ text: "🔥".repeat(TEXT_MAX_LENGTH) })), true);
  });

  it("accepts display name at max length and rejects one character more", () => {
    assert.equal(validate(commentEvent({ displayName: "n".repeat(DISPLAY_NAME_MAX_LENGTH) })), true);
    assert.equal(validate(commentEvent({ displayName: "n".repeat(DISPLAY_NAME_MAX_LENGTH + 1) })), false);
  });

  it("accepts event id at max length and rejects one character more", () => {
    assert.equal(validate(commentEvent({ eventId: "e".repeat(OPAQUE_ID_MAX_LENGTH) })), true);
    assert.equal(validate(commentEvent({ eventId: "e".repeat(OPAQUE_ID_MAX_LENGTH + 1) })), false);
  });

  it("keeps platform_user_id separate from display_name as the identity", () => {
    const event = commentEvent();
    const { platform_user_id: _removed, ...userWithoutId } = event.user;
    assert.equal(validate({ ...event, user: userWithoutId }), false);
  });

  it("accepts arbitrary connector fields only inside extensions", () => {
    const event = commentEvent();
    assert.equal(validate({ ...event, extensions: { custom_flag: true } }), true);
    assert.equal(validate({ ...event, custom_flag: true }), false);
  });
});
