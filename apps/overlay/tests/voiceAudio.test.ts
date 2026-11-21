import { describe, expect, it, vi } from "vitest";
import type { VoiceAudioManifest } from "@live-quiz-studio/contracts-ts";
import { createAudioElementOutput } from "../src/audio/audioOutput.ts";
import { PlaybackAckSender, buildAck } from "../src/audio/playbackAck.ts";
import { fetchVoiceArtifact, verifyVoiceWav, voiceJobKey, webCryptoSha256 } from "../src/audio/voiceArtifact.ts";

// WAV golden 10 ms (PCM silence) của contract, nạp nguyên byte qua Vite `?inline` (data URL base64).
const wavDataUrls = import.meta.glob<string>("@contracts/fixtures/scenarios/voice-playback/short.wav", { query: "?inline", import: "default", eager: true });
const wavDataUrl = Object.values(wavDataUrls)[0] ?? "";
const goldenWav = Uint8Array.from(atob(wavDataUrl.slice(wavDataUrl.indexOf(",") + 1)), (char) => char.charCodeAt(0));
const manifestFixtures = import.meta.glob<{ readonly message: VoiceAudioManifest }>("@contracts/fixtures/voice-audio-manifest/valid/short.json", { import: "default", eager: true });
const shortManifest = Object.values(manifestFixtures)[0]?.message as VoiceAudioManifest;
const sha256 = webCryptoSha256;

function response(status: number, body?: BodyInit | null): Response {
  return new Response(status === 204 ? null : (body ?? null), { status });
}

describe("voice artifact", () => {
  it("job key là base64url không padding của UTF-8, giống Local API", () => {
    expect(voiceJobKey("voice-1")).toBe("dm9pY2UtMQ");
    expect(voiceJobKey("..")).toBe("Li4");
    expect(voiceJobKey("giọng/一?job")).not.toMatch(/[+/=%]/u);
  });

  it("chấp nhận WAV golden và từ chối byte/độ dài/hash sai", async () => {
    expect(await verifyVoiceWav(shortManifest, goldenWav, sha256)).toBe(true);
    const tampered = goldenWav.slice();
    tampered[100] = (tampered[100] ?? 0) ^ 1;
    expect(await verifyVoiceWav(shortManifest, tampered, sha256)).toBe(false);
    const badHeader = goldenWav.slice();
    badHeader[24] = 0x80;
    expect(await verifyVoiceWav(shortManifest, badHeader, sha256)).toBe(false);
    expect(await verifyVoiceWav({ ...shortManifest, byte_length: 526 }, goldenWav, sha256)).toBe(false);
    expect(await verifyVoiceWav({ ...shortManifest, duration_ms: 11 }, goldenWav, sha256)).toBe(false);
  });

  it("fetch dùng bearer header, không đưa token vào URL, và phân loại lỗi", async () => {
    const calls: { url: string; init: RequestInit }[] = [];
    const serve = (manifest: unknown, wav: Uint8Array, manifestStatus = 200) =>
      vi.fn(async (url: string, init: RequestInit) => {
        calls.push({ url, init });
        if (url.endsWith("/manifest")) return response(manifestStatus, JSON.stringify(manifest));
        return response(200, wav as BlobPart as BodyInit);
      });
    const ok = await fetchVoiceArtifact("voice-1", { fetch: serve(shortManifest, goldenWav), token: "secret-token", sha256 });
    expect(ok.ok).toBe(true);
    expect(calls.map((call) => call.url)).toEqual(["../voice/dm9pY2UtMQ/manifest", "../voice/dm9pY2UtMQ"]);
    expect(calls.every((call) => !call.url.includes("secret-token"))).toBe(true);
    expect(calls[0]?.init.headers).toEqual({ Authorization: "Bearer secret-token" });

    const cases: [Parameters<typeof serve>, string][] = [
      [[shortManifest, goldenWav, 503], "media_error"],
      [[{ ...shortManifest, format: "mp3" }, goldenWav], "decode_error"],
      [[{ ...shortManifest, voice_job_id: "voice-2" }, goldenWav], "decode_error"],
      [[{ ...shortManifest, audio_sha256: "0".repeat(64) }, goldenWav], "decode_error"],
    ];
    for (const [args, failure] of cases) {
      const result = await fetchVoiceArtifact("voice-1", { fetch: serve(...args), token: "t", sha256 });
      expect(result).toEqual({ ok: false, failure });
    }
    const offline = await fetchVoiceArtifact("voice-1", { fetch: () => Promise.reject(new TypeError("offline")), token: "t", sha256 });
    expect(offline).toEqual({ ok: false, failure: "media_error" });
  });
});

describe("playback ACK", () => {
  const target = { sessionId: "session-1", roundId: "round-1", voiceJobId: "voice-1" };
  const base = { clientId: "overlay-1", now: () => new Date("2026-11-19T10:00:00.000Z") };

  it("dựng ACK đúng contract: started luôn elapsed 0, failed có failure_code", () => {
    expect(buildAck(target, "playback_started", base, "ack-1", 1234)).toMatchObject({ playback_elapsed_ms: 0, occurred_at: "2026-11-19T10:00:00.000Z" });
    expect(buildAck(target, "playback_completed", base, "ack-2", 99_999)?.playback_elapsed_ms).toBe(30_000);
    expect(buildAck(target, "playback_failed", base, "ack-3", 10, "autoplay_blocked")).toMatchObject({ failure_code: "autoplay_blocked" });
    expect(buildAck(target, "playback_completed", base, "ack-4", 10)).not.toHaveProperty("failure_code");
    expect(buildAck({ ...target, sessionId: "" }, "playback_started", base, "ack-5", 0)).toBeNull();
  });

  it("retry 5xx với cùng event_id, không retry 4xx, event_id ổn định theo job+event", async () => {
    const bodies: string[] = [];
    const statuses = [503, 204, 400];
    const fetch = vi.fn(async (_url: string, init: RequestInit) => {
      bodies.push(String(init.body));
      return response(statuses.shift() ?? 204);
    });
    let id = 0;
    const sender = new PlaybackAckSender({ fetch, token: "t", newEventId: () => `id-${(id += 1)}`, delay: () => Promise.resolve(), ...base });
    expect(await sender.send(target, "playback_started", 0)).toBe(true);
    expect(bodies).toHaveLength(2);
    expect(bodies[0]).toBe(bodies[1]);
    expect(await sender.send(target, "playback_started", 0)).toBe(false); // 400: không retry
    expect(bodies).toHaveLength(3);
    expect(JSON.parse(bodies[2] ?? "{}").event_id).toBe("id-1");
    await sender.send(target, "playback_completed", 500);
    expect(JSON.parse(bodies[3] ?? "{}").event_id).toBe("id-2");
  });
});

class FakeAudio extends EventTarget {
  src = "";
  preload = "";
  currentTime = 0;
  playResults: (Error | null)[] = [];
  plays = 0;
  play(): Promise<void> {
    this.plays += 1;
    const next = this.playResults.shift() ?? null;
    return next === null ? Promise.resolve() : Promise.reject(next);
  }
  pause(): void {}
  load(): void {}
  removeAttribute(name: string): void {
    if (name === "src") this.src = "";
  }
}

function harness(result: Awaited<ReturnType<typeof fetchVoiceArtifact>>) {
  const audio = new FakeAudio();
  const target = new EventTarget();
  const acks: { type: string; failure: string | undefined }[] = [];
  const sender = { send: vi.fn(async (_t: unknown, type: string, _e: number, failure?: string) => (acks.push({ type, failure }), true)) };
  const revoked: string[] = [];
  const ended: string[] = [];
  const output = createAudioElementOutput((id) => ended.push(id), {
    loadArtifact: () => Promise.resolve(result),
    acks: sender as unknown as PlaybackAckSender,
    createObjectUrl: () => "blob:voice-1",
    revokeObjectUrl: (url) => revoked.push(url),
    createAudio: () => audio as unknown as HTMLAudioElement,
    target: target as unknown as Window,
  });
  const job = { voiceJobId: "voice-1", ack: { sessionId: "s", roundId: "r", voiceJobId: "voice-1" } };
  const flush = () => new Promise((resolve) => setTimeout(resolve, 0));
  return { audio, target, acks, revoked, ended, output, job, flush };
}

describe("audio output", () => {
  const ok = { ok: true as const, manifest: shortManifest, wav: goldenWav };

  it("phát qua blob URL, ACK started rồi completed, revoke khi xong", async () => {
    const h = harness(ok);
    h.output.start(h.job);
    await h.flush();
    expect(h.audio.src).toBe("blob:voice-1");
    h.audio.dispatchEvent(new Event("playing"));
    h.audio.dispatchEvent(new Event("playing"));
    h.audio.currentTime = 0.01;
    h.audio.dispatchEvent(new Event("ended"));
    expect(h.acks).toEqual([
      { type: "playback_started", failure: undefined },
      { type: "playback_completed", failure: undefined },
    ]);
    expect(h.revoked).toEqual(["blob:voice-1"]);
    expect(h.ended).toEqual(["voice-1"]);
  });

  it("artifact lỗi → playback_failed với failure_code, không phát", async () => {
    const h = harness({ ok: false, failure: "decode_error" });
    h.output.start(h.job);
    await h.flush();
    expect(h.audio.plays).toBe(0);
    expect(h.acks).toEqual([{ type: "playback_failed", failure: "decode_error" }]);
    expect(h.ended).toEqual(["voice-1"]);
  });

  it("autoplay bị chặn: báo một lần, vẫn phát lại sau tương tác mà không ACK thêm", async () => {
    const h = harness(ok);
    h.audio.playResults = [new DOMException("blocked", "NotAllowedError")];
    h.output.start(h.job);
    await h.flush();
    expect(h.acks).toEqual([{ type: "playback_failed", failure: "autoplay_blocked" }]);
    h.target.dispatchEvent(new Event("pointerdown"));
    await h.flush();
    expect(h.audio.plays).toBe(2);
    h.audio.dispatchEvent(new Event("playing"));
    h.audio.dispatchEvent(new Event("ended"));
    expect(h.acks).toHaveLength(1);
    expect(h.revoked).toEqual(["blob:voice-1"]);
  });

  it("stop từ Engine/mute dừng và revoke nhưng không ACK", async () => {
    const h = harness(ok);
    h.output.start(h.job);
    await h.flush();
    h.output.stop("voice-1");
    expect(h.revoked).toEqual(["blob:voice-1"]);
    expect(h.acks).toEqual([]);
    expect(h.ended).toEqual([]);
    h.output.dispose();
  });
});
