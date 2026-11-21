/**
 * Phát audio của voice job trong OBS Browser Source theo contract voice playback v1.
 *
 * - Artifact tải bằng authenticated `fetch` (voiceArtifact.ts), kiểm WAV rồi phát qua Blob/object
 *   URL; URL được revoke khi job dừng, kết thúc hoặc unmount. CSP cho phép `media-src blob:`.
 * - ACK: `playback_started` khi audio thật sự chạy, `playback_completed` khi hết,
 *   `playback_failed` với failure_code cố định khi tải/kiểm/phát lỗi. ACK chỉ là observation.
 * - OBS cho phép autoplay; trình duyệt thường chặn tới khi có tương tác. Khi bị chặn, output
 *   báo `autoplay_blocked` (Engine kết thúc job) và vẫn thử lại ở tương tác đầu tiên để preview.
 */
import type { ArtifactResult } from "./voiceArtifact.ts";
import type { AckTarget, FailureCode, PlaybackAckSender } from "./playbackAck.ts";

export interface AudioJob {
  readonly voiceJobId: string;
  /** null khi thiếu client_id/session: vẫn phát, không gửi ACK (Engine dùng timeout). */
  readonly ack: AckTarget | null;
}

export interface AudioOutput {
  start(job: AudioJob): void;
  stop(voiceJobId: string): void;
  dispose(): void;
}

export interface AudioOutputDeps {
  readonly loadArtifact: (voiceJobId: string) => Promise<ArtifactResult>;
  readonly acks: PlaybackAckSender | null;
  readonly createObjectUrl: (blob: Blob) => string;
  readonly revokeObjectUrl: (url: string) => void;
  readonly createAudio: () => HTMLAudioElement;
  readonly target: Pick<Window, "addEventListener" | "removeEventListener">;
}

interface Current {
  readonly job: AudioJob;
  url: string | null;
  started: boolean;
  /** Đã gửi ACK kết thúc (completed/failed); không gửi thêm cho job này. */
  settled: boolean;
}

export function createAudioElementOutput(onEnded: (voiceJobId: string) => void, deps: AudioOutputDeps): AudioOutput {
  const audio = deps.createAudio();
  audio.preload = "auto";
  let current: Current | null = null;
  let pendingUnlock = false;

  const ack = (state: Current, eventType: "playback_started" | "playback_completed" | "playback_failed", failure?: FailureCode) => {
    if (state.job.ack === null || deps.acks === null) return;
    void deps.acks.send(state.job.ack, eventType, audio.currentTime * 1000, failure);
  };

  const release = (state: Current) => {
    if (state.url !== null) deps.revokeObjectUrl(state.url);
    state.url = null;
    audio.pause();
    audio.removeAttribute("src");
    audio.load();
  };

  const finish = (state: Current, outcome: "completed" | FailureCode) => {
    if (current !== state) return;
    if (!state.settled) {
      state.settled = true;
      if (outcome === "completed") ack(state, "playback_completed");
      else ack(state, "playback_failed", outcome);
    }
    current = null;
    pendingUnlock = false;
    release(state);
    onEnded(state.job.voiceJobId);
  };

  audio.addEventListener("playing", () => {
    if (current === null || current.started || current.settled) return;
    current.started = true;
    ack(current, "playback_started");
  });
  audio.addEventListener("ended", () => {
    if (current !== null) finish(current, "completed");
  });
  audio.addEventListener("error", () => {
    if (current !== null && current.url !== null) finish(current, "media_error");
  });

  const tryPlay = (state: Current) => {
    audio.play().catch((error: unknown) => {
      if (current !== state) return;
      if (error instanceof DOMException && error.name === "NotAllowedError") {
        // Báo Engine một lần; vẫn giữ job để preview phát được sau click.
        if (!state.settled) {
          state.settled = true;
          ack(state, "playback_failed", "autoplay_blocked");
        }
        pendingUnlock = true;
        return;
      }
      finish(state, "media_error");
    });
  };

  const unlock = () => {
    if (!pendingUnlock || current === null) return;
    pendingUnlock = false;
    tryPlay(current);
  };
  deps.target.addEventListener("pointerdown", unlock);
  deps.target.addEventListener("keydown", unlock);

  return {
    start(job) {
      if (current !== null) release(current);
      const state: Current = { job, url: null, started: false, settled: false };
      current = state;
      void deps.loadArtifact(job.voiceJobId).then((result) => {
        if (current !== state) return;
        if (!result.ok) {
          finish(state, result.failure);
          return;
        }
        state.url = deps.createObjectUrl(new Blob([result.wav as BlobPart], { type: "audio/wav" }));
        audio.src = state.url;
        tryPlay(state);
      });
    },
    // Engine đã kết thúc job (completed/cancelled/timeout) hoặc mute: chỉ dừng, không ACK.
    stop(voiceJobId) {
      if (current === null || current.job.voiceJobId !== voiceJobId) return;
      const state = current;
      current = null;
      pendingUnlock = false;
      release(state);
    },
    dispose() {
      deps.target.removeEventListener("pointerdown", unlock);
      deps.target.removeEventListener("keydown", unlock);
      if (current !== null) release(current);
      current = null;
    },
  };
}
