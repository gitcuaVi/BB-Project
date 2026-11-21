import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { it } from "node:test";
import { parseContract, validateVoiceAudioManifest, validateVoicePlaybackAck, checkSchemaVersion, type VoiceAudioManifest, type VoicePlaybackAck } from "../src/index.ts";

it("generated audio manifest boundary validates metadata without granting autoplay", () => {
  const fixture = JSON.parse(readFileSync(new URL("../../../contracts/fixtures/voice-audio-manifest/valid/short.json", import.meta.url), "utf8")) as { message: unknown };
  const parsed = parseContract<VoiceAudioManifest>(validateVoiceAudioManifest, fixture.message);
  assert.ok(parsed.ok);
  assert.equal(parsed.value.format, "wav_pcm_s16le");
  assert.equal(parsed.value.sample_rate_hz, 24000);
  assert.equal("audio_url" in parsed.value, false);
  assert.equal(validateVoiceAudioManifest({ ...parsed.value, audio_url: "https://example.invalid/audio" }), false);
  assert.deepEqual(checkSchemaVersion("voice-audio-manifest", { schema_version: 2 }), { kind: "unsupported", received: 2, supported: 1 });
});
it("generated ACK boundary enforces failure fields and fixed event vocabulary", () => {
  const ack: VoicePlaybackAck = { schema_version: 1, event_id: "ack", event_type: "playback_failed", session_id: "s", round_id: "r", voice_job_id: "v", client_id: "c", occurred_at: "2026-11-20T00:00:00Z", playback_elapsed_ms: 0, failure_code: "decode_error" };
  assert.ok(parseContract<VoicePlaybackAck>(validateVoicePlaybackAck, ack).ok);
  const { failure_code: _failure, ...missingFailure } = ack;
  assert.equal(validateVoicePlaybackAck(missingFailure), false);
  assert.equal(validateVoicePlaybackAck({ ...ack, event_type: "playback_started" }), false);
  assert.equal(validateVoicePlaybackAck({ ...missingFailure, event_type: "playback_started", playback_elapsed_ms: 1 }), false);
});
