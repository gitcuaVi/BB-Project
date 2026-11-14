/**
 * Type-level test (kiểm bằng `tsc --noEmit`) + runtime test nhỏ: generated types phải chấp nhận
 * message hợp lệ, thu hẹp được theo discriminator, và từ chối các dạng sai ở compile time.
 */
import assert from "node:assert/strict";
import { describe, it } from "node:test";
import type { GameCommand, OverlayDelta, PlatformEvent, StateSyncClientMessage } from "../src/index.ts";

const hello: StateSyncClientMessage = { schema_version: 1, message_type: "hello" };

const comment: PlatformEvent = {
  schema_version: 1,
  event_id: "yt-1",
  platform: "youtube",
  room_id: "room-1",
  event_type: "comment",
  user: { platform_user_id: "UC-1", display_name: "Kyn" },
  content: { text: "lighter" },
  occurred_at: "2026-11-14T12:00:00.000Z",
  local_received_at_monotonic_ms: 1,
};

// @ts-expect-error  comment phải có content.text, không phải gift.
const wrongContent: PlatformEvent = { ...comment, content: { gift_id: "rose", gift_name: "Rose", gift_count: 1 } };

const startRound: GameCommand = {
  schema_version: 1,
  command_id: "cmd-0008",
  command_type: "start_round",
  session_id: "session-0001",
  actor: { role: "control", client_id: "studio-window-1" },
  issued_at: "2026-11-14T12:00:00.000Z",
  payload: { round_id: "round-0001" },
  expected_state: { session_state: "active", round_state: "preparing" },
};

function payloadKind(delta: OverlayDelta): string {
  switch (delta.delta_type) {
    case "round_timer_updated":
      // Thu hẹp theo discriminator: payload có round_id + timer.
      return `${delta.payload.round_id}:${delta.payload.timer === null ? "closed" : "open"}`;
    case "comment_added":
      return delta.payload.comment.comment_id;
    default:
      return delta.delta_type;
  }
}

describe("generated types", () => {
  it("narrow overlay deltas by delta_type", () => {
    const delta: OverlayDelta = {
      schema_version: 1,
      message_type: "delta",
      stream_id: "s-1",
      sequence_number: 2,
      emitted_at: "2026-11-14T12:00:00.000Z",
      server_monotonic_ms: 10,
      delta_type: "round_timer_updated",
      payload: { round_id: "round-1", timer: null },
    };
    assert.equal(payloadKind(delta), "round-1:closed");
  });

  it("compile-time examples are plain data", () => {
    assert.equal(hello.message_type, "hello");
    assert.equal(comment.event_type, "comment");
    assert.equal(wrongContent.event_type, "comment");
    assert.equal(startRound.command_type, "start_round");
  });
});
