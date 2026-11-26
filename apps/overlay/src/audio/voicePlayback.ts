/**
 * Quyết định phát voice job từ `voice.current_job` do Engine gửi. Pure, deterministic.
 *
 * - Mỗi `voice_job_id` phát tối đa một lần (nhớ 100 ID gần nhất).
 * - Chỉ bắt đầu job khi thấy nó chuyển sang `playing` qua delta trực tiếp. Job đã `playing` hoặc
 *   đã kết thúc trong snapshot (mới mở/refresh/resync) thì không phát, vì đã lỡ phần đầu và
 *   Engine tự timeout. Nhờ vậy reconnect không phát lại job đã completed.
 * - Job mới tới khi job trước còn đang phát thì xếp hàng FIFO, không phát chồng.
 * - `completed`/`failed`/`cancelled`/`timed_out` dừng job đó (nếu đang phát) và bỏ khỏi hàng đợi.
 * - Emergency mute dừng mọi thứ và bỏ hàng đợi.
 *
 * Snapshot thay thế trạng thái đồng bộ: dừng audio cũ và xoá queue, kể cả khi job mới khác ID
 * hoặc null. AudioOutput do App cung cấp tải artifact, phát và gửi ACK theo contract 00.05.
 */
import type { VoiceJob } from "../contract/types.ts";

export const MAX_REMEMBERED_JOBS = 100;

export interface PlaybackState {
  readonly playingJobId: string | null;
  readonly queue: readonly string[];
  readonly handledJobIds: readonly string[];
  readonly isMuted: boolean;
}

export type PlaybackCommand = { readonly kind: "start"; readonly jobId: string } | { readonly kind: "stop"; readonly jobId: string };

export interface PlaybackTransition {
  readonly state: PlaybackState;
  readonly commands: readonly PlaybackCommand[];
}

export const initialPlaybackState: PlaybackState = { playingJobId: null, queue: [], handledJobIds: [], isMuted: false };

const FINISHED = new Set<VoiceJob["status"]>(["completed", "failed", "cancelled", "timed_out"]);

function remember(ids: readonly string[], jobId: string): readonly string[] {
  return ids.includes(jobId) ? ids : [...ids, jobId].slice(-MAX_REMEMBERED_JOBS);
}

function startNext(state: PlaybackState, commands: PlaybackCommand[]): PlaybackState {
  if (state.playingJobId !== null || state.isMuted) return state;
  const [next, ...rest] = state.queue;
  if (next === undefined) return state;
  commands.push({ kind: "start", jobId: next });
  return { ...state, playingJobId: next, queue: rest };
}

/** `source = "snapshot"` khi job đến từ snapshot (mới kết nối), `"delta"` khi là cập nhật trực tiếp. */
export function observeVoiceJob(state: PlaybackState, job: VoiceJob | null, source: "snapshot" | "delta"): PlaybackTransition {
  const commands: PlaybackCommand[] = [];
  if (source === "snapshot") {
    if (state.playingJobId !== null) commands.push({ kind: "stop", jobId: state.playingJobId });
    const handledJobIds = job !== null && (job.status === "playing" || FINISHED.has(job.status))
      ? remember(state.handledJobIds, job.voice_job_id)
      : state.handledJobIds;
    return { state: { ...state, playingJobId: null, queue: [], handledJobIds }, commands };
  }
  if (job === null) return { state, commands };

  if (FINISHED.has(job.status)) {
    let next: PlaybackState = { ...state, queue: state.queue.filter((id) => id !== job.voice_job_id), handledJobIds: remember(state.handledJobIds, job.voice_job_id) };
    if (next.playingJobId === job.voice_job_id) {
      commands.push({ kind: "stop", jobId: job.voice_job_id });
      next = startNext({ ...next, playingJobId: null }, commands);
    }
    return { state: next, commands };
  }

  if (job.status !== "playing" || state.handledJobIds.includes(job.voice_job_id)) {
    return { state, commands };
  }
  const handled = remember(state.handledJobIds, job.voice_job_id);
  if (state.isMuted) {
    return { state: { ...state, handledJobIds: handled }, commands };
  }
  const queued = { ...state, handledJobIds: handled, queue: [...state.queue, job.voice_job_id] };
  return { state: startNext(queued, commands), commands };
}

/** Audio output báo đã phát xong (hoặc lỗi) job đang phát. */
export function playbackEnded(state: PlaybackState, jobId: string): PlaybackTransition {
  if (state.playingJobId !== jobId) return { state, commands: [] };
  const commands: PlaybackCommand[] = [];
  return { state: startNext({ ...state, playingJobId: null }, commands), commands };
}

export function setMuted(state: PlaybackState, isMuted: boolean): PlaybackTransition {
  if (!isMuted) return { state: { ...state, isMuted }, commands: [] };
  const commands: PlaybackCommand[] = state.playingJobId === null ? [] : [{ kind: "stop", jobId: state.playingJobId }];
  return { state: { ...state, isMuted, playingJobId: null, queue: [] }, commands };
}
