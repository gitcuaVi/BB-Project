import { describe, expect, it } from "vitest";
import type { StateSyncClientMessage, StreamMessage } from "../src/contract/types.ts";
import { isValidClientMessage, parseStreamMessage } from "../src/contract/validate.ts";
import { type OverlayState, applyStreamMessage, helloMessage, initialOverlayState, rejectInvalidMessage } from "../src/sync/overlayState.ts";
import { decideSyncAction } from "../src/sync/syncRules.ts";
import { clientMessageFixtures, deltaFixtures, snapshotFixtures, syncScenarios, validSnapshot } from "./fixtures.ts";

function parse(message: unknown): StreamMessage {
  const result = parseStreamMessage(JSON.stringify(message));
  if (!result.ok) throw new Error(`fixture rejected: ${result.reason}`);
  return result.value;
}

describe("contract fixtures through the overlay's generated validators", () => {
  it.each([...snapshotFixtures, ...deltaFixtures])("%s matches expected_valid", (_name, fixture) => {
    expect(parseStreamMessage(JSON.stringify(fixture.message)).ok).toBe(fixture.expected_valid);
  });

  it.each(clientMessageFixtures)("client message %s matches expected_valid", (_name, fixture) => {
    expect(isValidClientMessage(fixture.message as StateSyncClientMessage)).toBe(fixture.expected_valid);
  });

  it("rejects malformed JSON and unknown message types", () => {
    expect(parseStreamMessage("{").ok).toBe(false);
    expect(parseStreamMessage(JSON.stringify({ message_type: "command" })).ok).toBe(false);
  });
});

describe("state-sync scenarios (same fixtures as contracts reference implementation)", () => {
  it.each(syncScenarios)("%s", (_name, scenario) => {
    let state: OverlayState = initialOverlayState;
    scenario.steps.forEach((step, index) => {
      const message = parse(step.message);
      expect(decideSyncAction(state.cursor, message).action, `step ${index}`).toBe(step.expected_action);
      const transition = applyStreamMessage(state, message, 1_000 * index);
      if (step.expected_action === "request_resync") {
        expect(transition.outgoing).toMatchObject({ message_type: "resync_request", resync_reason: step.expected_resync_reason });
        expect(transition.outgoing === null || isValidClientMessage(transition.outgoing)).toBe(true);
      } else {
        expect(transition.outgoing, `step ${index}`).toBeNull();
      }
      state = transition.state;
    });
  });
});

describe("overlay reducer", () => {
  const snapshot = parse(validSnapshot("round-accepting-answers"));

  function delta(sequence: number, deltaType: string, payload: unknown): StreamMessage {
    return parse({
      schema_version: 1,
      message_type: "delta",
      stream_id: snapshot.stream_id,
      sequence_number: sequence,
      emitted_at: "2026-11-14T12:10:01.000Z",
      server_monotonic_ms: snapshot.server_monotonic_ms + 1_000,
      delta_type: deltaType,
      payload,
    });
  }

  const effect = { effect: { effect_id: "effect-1", effect_type: "correct_answer" } };

  it("renders the full state from one snapshot", () => {
    const { state } = applyStreamMessage(initialOverlayState, snapshot, 5);
    expect(state.view?.round?.round_state).toBe("accepting_answers");
    expect(state.view?.clock).toEqual({ serverMonotonicMs: snapshot.server_monotonic_ms, localReceivedAtMs: 5 });
  });

  it("does not replay an effect when the same delta arrives twice", () => {
    let state = applyStreamMessage(initialOverlayState, snapshot, 0).state;
    const first = applyStreamMessage(state, delta(snapshot.sequence_number + 1, "effect_triggered", effect), 1);
    expect(first.newEffects.map((item) => item.effect_id)).toEqual(["effect-1"]);
    state = first.state;
    expect(applyStreamMessage(state, delta(snapshot.sequence_number + 1, "effect_triggered", effect), 2).newEffects).toEqual([]);
    // Cùng effect_id ở sequence mới (server replay sau reconnect) cũng không phát lại.
    expect(applyStreamMessage(state, delta(snapshot.sequence_number + 2, "effect_triggered", effect), 3).newEffects).toEqual([]);
  });

  it("ignores timer and stats deltas for a different round", () => {
    const state = applyStreamMessage(initialOverlayState, snapshot, 0).state;
    const next = applyStreamMessage(state, delta(snapshot.sequence_number + 1, "round_timer_updated", { round_id: "round-other", timer: null }), 1);
    expect(next.state.view?.round?.timer).toEqual(state.view?.round?.timer);
  });

  it("closes the timer when the engine sends a null timer for the current round", () => {
    const state = applyStreamMessage(initialOverlayState, snapshot, 0).state;
    const roundId = state.view?.round?.round_id ?? "";
    const next = applyStreamMessage(state, delta(snapshot.sequence_number + 1, "round_timer_updated", { round_id: roundId, timer: null }), 1);
    expect(next.state.view?.round?.timer).toBeNull();
  });

  it("sends hello with the cursor after reconnect so the server can replay deltas", () => {
    const state = applyStreamMessage(initialOverlayState, snapshot, 0).state;
    expect(helloMessage(initialOverlayState)).toEqual({ schema_version: 1, message_type: "hello" });
    expect(helloMessage(state)).toEqual({
      schema_version: 1,
      message_type: "hello",
      last_stream_id: snapshot.stream_id,
      last_applied_sequence_number: snapshot.sequence_number,
    });
  });

  it("requests a snapshot instead of guessing when a message fails validation", () => {
    const state = applyStreamMessage(initialOverlayState, snapshot, 0).state;
    const transition = rejectInvalidMessage(state);
    expect(transition.outgoing).toMatchObject({ message_type: "resync_request", resync_reason: "apply_failed" });
    expect(transition.state.cursor?.isAwaitingSnapshot).toBe(true);
    expect(rejectInvalidMessage(transition.state).outgoing).toBeNull();
  });
});
