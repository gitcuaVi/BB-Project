import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { describe, it } from "node:test";
import { loadFixtures, loadSchemas, compileSchema } from "./contract-registry.ts";
import { matchesAudioArtifact, observeAcknowledgement, type AudioDescriptor, type AckObservation, type PlaybackOwner } from "./voice-playback-rules.ts";

const manifest = JSON.parse(readFileSync(new URL("../fixtures/voice-audio-manifest/valid/short.json", import.meta.url), "utf8")).message as AudioDescriptor;
const wav = readFileSync(new URL("../fixtures/scenarios/voice-playback/short.wav", import.meta.url));
const started = JSON.parse(readFileSync(new URL("../fixtures/voice-playback-ack/valid/started.json", import.meta.url), "utf8")).message as AckObservation;
const completed = JSON.parse(readFileSync(new URL("../fixtures/voice-playback-ack/valid/completed.json", import.meta.url), "utf8")).message as AckObservation;
const failed = JSON.parse(readFileSync(new URL("../fixtures/voice-playback-ack/valid/failed-autoplay_blocked.json", import.meta.url), "utf8")).message as AckObservation;
const owner = (): PlaybackOwner => ({ session_id: "session-1", round_id: "round-1", voice_job_id: "voice-1", client_id: "overlay-1", deadline_ms: 100, started: false, terminal: false, observations: new Map() });

describe("voice audio binary conformance", () => {
  it("canonical job keys preserve opaque IDs without URL dot-segment normalization", () => {
    for (const id of [".", "..", "giọng/一?job", "a%2Fb", "#fragment", " "]) {
      const key = Buffer.from(id, "utf8").toString("base64url");
      const path = `/voice/${key}/manifest`;
      assert.equal(new URL(path, "http://127.0.0.1:21337").pathname, path);
      assert.equal(Buffer.from(key, "base64url").toString("utf8"), id);
      assert.match(key, /^[A-Za-z0-9_-]+$/);
    }
  });
  it("golden WAV matches exact PCM header, duration, bytes and SHA-256", () => assert.equal(matchesAudioArtifact(manifest, wav), true));
  it("schema deliberately cannot assert cross-field arithmetic; binary consumer must", () => {
    const schema = loadSchemas().find((schema) => schema.name === "voice-audio-manifest");
    assert.ok(schema);
    const inconsistent = { ...manifest, duration_ms: 11 };
    assert.equal(compileSchema(schema)(inconsistent), true);
    assert.equal(matchesAudioArtifact(inconsistent, wav), false);
  });
  it("rejects truncated, trailing, wrong header/rate/hash/sample declarations", () => {
    assert.equal(matchesAudioArtifact(manifest, wav.subarray(0, 20)), false);
    assert.equal(matchesAudioArtifact(manifest, Buffer.concat([wav, Buffer.from([0])])), false);
    for (const offset of [0, 4, 8, 16, 20, 22, 24, 28, 32, 34, 36, 40, 44]) {
      const corrupt = Buffer.from(wav); corrupt[offset] = (corrupt[offset] ?? 0) ^ 1;
      assert.equal(matchesAudioArtifact(manifest, corrupt), false, `offset ${offset}`);
    }
    assert.equal(matchesAudioArtifact({ ...manifest, sample_count: 241 }, wav), false);
  });
  it("fixtures cover every ACK event and fixed failure code", () => {
    const messages = loadFixtures("voice-playback-ack").filter((fixture) => fixture.isExpectedValid).map((fixture) => fixture.message as Record<string, unknown>);
    assert.deepEqual(new Set(messages.map((message) => message.event_type)), new Set(["playback_started", "playback_completed", "playback_failed"]));
    assert.equal(new Set(messages.map((message) => message.failure_code).filter((code) => code !== undefined)).size, 6);
  });
});
describe("ACK owner conformance, independent of game scoring", () => {
  it("started/completed act once and preserve payload identity on retry", () => {
    const state = owner();
    assert.equal(observeAcknowledgement(state, started, 1), "started");
    assert.equal(observeAcknowledgement(state, started, 2), "duplicate");
    assert.equal(observeAcknowledgement(state, { ...started, event_type: "playback_completed" }, 2), "conflict");
    assert.equal(observeAcknowledgement(state, completed, 10), "completed");
    assert.equal(observeAcknowledgement(state, completed, 11), "duplicate");
    assert.equal(observeAcknowledgement(state, { ...completed, event_id: "new-late-id" }, 12), "ignored");
  });
  it("reordered completion, wrong owner/context and timeout cannot finish a new job", () => {
    const state = owner();
    assert.equal(observeAcknowledgement(state, completed, 1), "ignored");
    for (const key of ["session_id", "round_id", "voice_job_id", "client_id"] as const) assert.equal(observeAcknowledgement(state, { ...started, [key]: "stale" }, 2), "ignored");
    assert.equal(observeAcknowledgement(state, started, 101), "ignored");
    assert.equal(state.terminal, false);
  });
  it("failure before started is terminal and replay requires a fresh job ID", () => {
    const state = owner();
    assert.equal(observeAcknowledgement(state, failed, 1), "failed");
    assert.equal(observeAcknowledgement(state, { ...started, event_id: "late-start" }, 2), "ignored");
    assert.equal(observeAcknowledgement(state, { ...started, voice_job_id: "replay-job" }, 3), "ignored");
  });
  it("at deadline the first owner transition wins; an already timed-out job ignores ACK", () => {
    const state = owner();
    assert.equal(observeAcknowledgement(state, failed, 100), "failed");
    const timedOut = owner(); timedOut.terminal = true;
    assert.equal(observeAcknowledgement(timedOut, failed, 100), "ignored");
  });
});
