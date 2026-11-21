/**
 * Tải audio của voice job theo contract voice playback v1 (contracts/events/voice-playback.v1.md).
 *
 * - Path dùng `job_key` = base64url không padding của UTF-8 `voice_job_id` (ID có thể chứa `/`, `..`).
 * - Bearer token đi trong header của `fetch`, không bao giờ trong query của HTMLAudioElement.
 * - Manifest qua validator sinh từ schema; WAV được kiểm header/độ dài/sample/duration/SHA-256
 *   trước khi phát. Sai bất kỳ điểm nào → `decode_error`; lỗi mạng/HTTP → `media_error`.
 */
import { validateVoiceAudioManifest } from "@live-quiz-studio/contracts-ts/validators/voice-audio-manifest.js";
import type { VoiceAudioManifest } from "@live-quiz-studio/contracts-ts";

const HEADER_BYTES = 44;
const SAMPLE_RATE_HZ = 24_000;
const SAMPLES_PER_MS = 24;

export type ArtifactFailure = "media_error" | "decode_error";

export type ArtifactResult =
  | { readonly ok: true; readonly manifest: VoiceAudioManifest; readonly wav: Uint8Array }
  | { readonly ok: false; readonly failure: ArtifactFailure };

export interface ArtifactDeps {
  readonly fetch: (url: string, init: RequestInit) => Promise<Response>;
  readonly token: string;
  /** SHA-256; inject để test deterministic (mặc định `crypto.subtle`). */
  readonly sha256: (bytes: Uint8Array) => Promise<Uint8Array>;
  /** Thư mục chứa route voice, tương đối với trang overlay `/overlay/`. */
  readonly basePath?: string;
}

/** Canonical unpadded base64url của UTF-8, giống Local API `VoiceJobId::job_key`. */
export function voiceJobKey(voiceJobId: string): string {
  const bytes = new TextEncoder().encode(voiceJobId);
  let binary = "";
  for (const byte of bytes) binary += String.fromCharCode(byte);
  return btoa(binary).replaceAll("+", "-").replaceAll("/", "_").replace(/=+$/u, "");
}

export function voiceRoute(voiceJobId: string, basePath = "../voice/"): string {
  return `${basePath}${voiceJobKey(voiceJobId)}`;
}

export async function webCryptoSha256(bytes: Uint8Array): Promise<Uint8Array> {
  return new Uint8Array(await crypto.subtle.digest("SHA-256", bytes as BufferSource));
}

function hex(bytes: Uint8Array): string {
  return Array.from(bytes, (byte) => byte.toString(16).padStart(2, "0")).join("");
}

function canonicalHeader(dataBytes: number): Uint8Array {
  const header = new Uint8Array(HEADER_BYTES);
  const view = new DataView(header.buffer);
  const ascii = (offset: number, text: string) => {
    for (let index = 0; index < text.length; index += 1) header[offset + index] = text.charCodeAt(index);
  };
  ascii(0, "RIFF");
  view.setUint32(4, dataBytes + 36, true);
  ascii(8, "WAVEfmt ");
  view.setUint32(16, 16, true);
  view.setUint16(20, 1, true);
  view.setUint16(22, 1, true);
  view.setUint32(24, SAMPLE_RATE_HZ, true);
  view.setUint32(28, SAMPLE_RATE_HZ * 2, true);
  view.setUint16(32, 2, true);
  view.setUint16(34, 16, true);
  ascii(36, "data");
  view.setUint32(40, dataBytes, true);
  return header;
}

/** Kiểm mọi invariant cross-field mà JSON Schema không kiểm được. */
export async function verifyVoiceWav(manifest: VoiceAudioManifest, wav: Uint8Array, sha256: ArtifactDeps["sha256"]): Promise<boolean> {
  const dataBytes = wav.length - HEADER_BYTES;
  if (wav.length !== manifest.byte_length || dataBytes <= 0 || dataBytes % 2 !== 0) return false;
  const sampleCount = dataBytes / 2;
  if (sampleCount !== manifest.sample_count || Math.ceil(sampleCount / SAMPLES_PER_MS) !== manifest.duration_ms) return false;
  const expected = canonicalHeader(dataBytes);
  if (!expected.every((byte, index) => wav[index] === byte)) return false;
  return hex(await sha256(wav)) === manifest.audio_sha256;
}

export async function fetchVoiceArtifact(voiceJobId: string, deps: ArtifactDeps): Promise<ArtifactResult> {
  const route = voiceRoute(voiceJobId, deps.basePath);
  const init: RequestInit = { headers: { Authorization: `Bearer ${deps.token}` }, cache: "no-store", credentials: "omit" };
  let manifestBody: unknown;
  let wav: Uint8Array;
  try {
    const manifestResponse = await deps.fetch(`${route}/manifest`, init);
    if (!manifestResponse.ok) return { ok: false, failure: "media_error" };
    manifestBody = await manifestResponse.json();
    if (!validateVoiceAudioManifest(manifestBody)) return { ok: false, failure: "decode_error" };
    const audioResponse = await deps.fetch(route, init);
    if (!audioResponse.ok) return { ok: false, failure: "media_error" };
    wav = new Uint8Array(await audioResponse.arrayBuffer());
  } catch {
    return { ok: false, failure: "media_error" };
  }
  const manifest = manifestBody as VoiceAudioManifest;
  if (manifest.voice_job_id !== voiceJobId) return { ok: false, failure: "decode_error" };
  if (!(await verifyVoiceWav(manifest, wav, deps.sha256))) return { ok: false, failure: "decode_error" };
  return { ok: true, manifest, wav };
}
