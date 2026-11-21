/**
 * Gửi playback acknowledgement (`POST ../voice/{job_key}/ack`) theo contract voice playback v1.
 *
 * ACK chỉ là observation: Engine/Voice owner quyết định state, không extend deadline. Mỗi
 * (job, event_type) có một `event_id` cố định, nên retry gửi đúng payload cũ và server dedup.
 * `client_id` phải khớp token overlay; Studio đặt nó trong URL Browser Source (`client=`).
 */
import { validateVoicePlaybackAck } from "@live-quiz-studio/contracts-ts/validators/voice-playback-ack.js";
import type { VoicePlaybackAck } from "@live-quiz-studio/contracts-ts";
import { voiceRoute } from "./voiceArtifact.ts";

export type AckEventType = VoicePlaybackAck["event_type"];
export type FailureCode = NonNullable<VoicePlaybackAck["failure_code"]>;

export interface AckTarget {
  readonly sessionId: string;
  readonly roundId: string;
  readonly voiceJobId: string;
}

export interface AckDeps {
  readonly fetch: (url: string, init: RequestInit) => Promise<Response>;
  readonly token: string;
  readonly clientId: string;
  readonly newEventId: () => string;
  readonly now: () => Date;
  readonly basePath?: string;
  /** Số lần thử lại khi lỗi mạng/5xx; 4xx không thử lại (payload/auth sai). */
  readonly retries?: number;
  readonly delay?: (ms: number) => Promise<void>;
}

const MAX_ELAPSED_MS = 30_000;
/** Đủ cho nhiều vòng; ID cũ bị quên chỉ ảnh hưởng retry rất muộn (server vẫn dedup theo ID). */
const MAX_REMEMBERED_EVENTS = 300;

export function buildAck(
  target: AckTarget,
  eventType: AckEventType,
  deps: Pick<AckDeps, "clientId" | "now">,
  eventId: string,
  elapsedMs: number,
  failureCode?: FailureCode,
): VoicePlaybackAck | null {
  const elapsed = eventType === "playback_started" ? 0 : Math.min(MAX_ELAPSED_MS, Math.max(0, Math.round(elapsedMs)));
  const ack = {
    schema_version: 1,
    event_id: eventId,
    event_type: eventType,
    session_id: target.sessionId,
    round_id: target.roundId,
    voice_job_id: target.voiceJobId,
    client_id: deps.clientId,
    occurred_at: deps.now().toISOString(),
    playback_elapsed_ms: elapsed,
    ...(eventType === "playback_failed" ? { failure_code: failureCode ?? "media_error" } : {}),
  };
  // Lỗi lập trình (ID quá dài, ...) không được gửi lên server.
  return validateVoicePlaybackAck(ack) ? (ack as VoicePlaybackAck) : null;
}

export class PlaybackAckSender {
  private readonly eventIds = new Map<string, string>();

  constructor(private readonly deps: AckDeps) {}

  /** Trả `true` khi server nhận (204). Không throw: ACK hỏng chỉ khiến Engine dùng timeout. */
  async send(target: AckTarget, eventType: AckEventType, elapsedMs: number, failureCode?: FailureCode): Promise<boolean> {
    const ack = buildAck(target, eventType, this.deps, this.eventIdFor(target, eventType), elapsedMs, failureCode);
    if (ack === null) return false;
    const body = JSON.stringify(ack);
    const retries = this.deps.retries ?? 2;
    const delay = this.deps.delay ?? ((ms) => new Promise((resolve) => setTimeout(resolve, ms)));
    for (let attempt = 0; attempt <= retries; attempt += 1) {
      try {
        const response = await this.deps.fetch(`${voiceRoute(target.voiceJobId, this.deps.basePath)}/ack`, {
          method: "POST",
          headers: { Authorization: `Bearer ${this.deps.token}`, "Content-Type": "application/json" },
          body,
          cache: "no-store",
          credentials: "omit",
        });
        if (response.status === 204) return true;
        if (response.status < 500) return false;
      } catch {
        // Lỗi mạng: thử lại với cùng event_id.
      }
      if (attempt < retries) await delay(200 * (attempt + 1));
    }
    return false;
  }

  private eventIdFor(target: AckTarget, eventType: AckEventType): string {
    const key = `${target.voiceJobId}\u0000${eventType}`;
    const existing = this.eventIds.get(key);
    if (existing !== undefined) return existing;
    const eventId = this.deps.newEventId();
    this.eventIds.set(key, eventId);
    if (this.eventIds.size > MAX_REMEMBERED_EVENTS) {
      const oldest = this.eventIds.keys().next().value;
      if (oldest !== undefined) this.eventIds.delete(oldest);
    }
    return eventId;
  }
}
