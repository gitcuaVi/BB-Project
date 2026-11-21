/** Reference conformance rules, not a runtime queue or authority to mutate game state. */
import { createHash } from "node:crypto";
import { canonicalizeJson } from "./canonical-json.ts";

export interface AudioDescriptor {
  readonly sample_count: number;
  readonly duration_ms: number;
  readonly byte_length: number;
  readonly audio_sha256: string;
}
export function matchesAudioArtifact(manifest: AudioDescriptor, wav: Buffer): boolean {
  if (wav.length < 46 || wav.length > 1_440_044 || wav.length !== manifest.byte_length) return false;
  return wav.toString("ascii", 0, 4) === "RIFF" && wav.readUInt32LE(4) === wav.length - 8
    && wav.toString("ascii", 8, 16) === "WAVEfmt " && wav.readUInt32LE(16) === 16
    && wav.readUInt16LE(20) === 1 && wav.readUInt16LE(22) === 1 && wav.readUInt32LE(24) === 24000
    && wav.readUInt32LE(28) === 48000 && wav.readUInt16LE(32) === 2 && wav.readUInt16LE(34) === 16
    && wav.toString("ascii", 36, 40) === "data" && wav.readUInt32LE(40) === 2 * manifest.sample_count
    && wav.length === 44 + 2 * manifest.sample_count && manifest.duration_ms === Math.ceil(manifest.sample_count / 24)
    && createHash("sha256").update(wav).digest("hex") === manifest.audio_sha256;
}
export interface AckObservation {
  readonly event_id: string;
  readonly event_type: string;
  readonly session_id: string;
  readonly round_id: string;
  readonly voice_job_id: string;
  readonly client_id: string;
}
export interface PlaybackOwner {
  readonly session_id: string;
  readonly round_id: string;
  readonly voice_job_id: string;
  readonly client_id: string;
  readonly deadline_ms: number;
  started: boolean;
  terminal: boolean;
  readonly observations: Map<string, string>;
}
export function observeAcknowledgement(owner: PlaybackOwner, ack: AckObservation, nowMs: number): string {
  if (["session_id", "round_id", "voice_job_id", "client_id"].some((key) => owner[key as keyof PlaybackOwner] !== ack[key as keyof AckObservation])) return "ignored";
  const key = canonicalizeJson([ack.client_id, ack.event_id]);
  const fingerprint = canonicalizeJson(ack);
  const previous = owner.observations.get(key);
  if (previous !== undefined) return previous === fingerprint ? "duplicate" : "conflict";
  owner.observations.set(key, fingerprint);
  if (owner.terminal || nowMs > owner.deadline_ms) return "ignored";
  if (ack.event_type === "playback_started") {
    if (owner.started) return "ignored";
    owner.started = true;
    return "started";
  }
  if (ack.event_type === "playback_completed" && !owner.started) return "ignored";
  owner.terminal = true;
  return ack.event_type === "playback_completed" ? "completed" : "failed";
}
