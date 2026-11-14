/**
 * State hiển thị của Overlay. Pure reducer: mỗi message đã validate → state mới + message cần
 * gửi lên (resync) + effect mới cần phát. Overlay không tính điểm và không tự quyết định deadline.
 */
import type {
  CommentView,
  ConnectorView,
  EffectView,
  GameSnapshot,
  LeaderboardView,
  OverlayDelta,
  RoundView,
  SessionView,
  StateSyncClientMessage,
  StreamMessage,
  VoiceJob,
  VoiceView,
} from "../contract/types.ts";
import { type SyncCursor, decideSyncAction } from "./syncRules.ts";

export const MAX_RECENT_COMMENTS = 50;
/** Số effect_id gần nhất được nhớ để không phát lại khi delta trùng. */
export const MAX_REMEMBERED_EFFECTS = 200;

/** Neo đồng hồ server vào đồng hồ local: `localNow ≈ serverMonotonicMs + offset`. */
export interface ClockAnchor {
  readonly serverMonotonicMs: number;
  readonly localReceivedAtMs: number;
}

export interface GameView {
  readonly session: SessionView | null;
  readonly round: RoundView | null;
  readonly leaderboard: LeaderboardView;
  readonly recentComments: readonly CommentView[];
  readonly voice: VoiceView;
  readonly connectors: readonly ConnectorView[];
  readonly clock: ClockAnchor;
}

export interface OverlayState {
  readonly cursor: SyncCursor | null;
  /** null cho tới snapshot đầu tiên: Overlay hiển thị "đang kết nối", không đoán state. */
  readonly view: GameView | null;
  readonly seenEffectIds: readonly string[];
}

/** Job voice vừa quan sát được và nguồn của nó (quy tắc phát khác nhau, xem audio/voicePlayback.ts). */
export interface VoiceObservation {
  readonly job: VoiceJob | null;
  readonly source: "snapshot" | "delta";
}

export interface Transition {
  readonly state: OverlayState;
  readonly outgoing: StateSyncClientMessage | null;
  readonly newEffects: readonly EffectView[];
  readonly voice: VoiceObservation | null;
}

export const initialOverlayState: OverlayState = { cursor: null, view: null, seenEffectIds: [] };

/** Message đầu tiên sau khi (re)connect: kèm cursor để server replay delta nếu còn trong buffer. */
export function helloMessage(state: OverlayState): StateSyncClientMessage {
  const cursor = state.cursor;
  if (cursor === null || cursor.isAwaitingSnapshot) {
    return { schema_version: 1, message_type: "hello" };
  }
  return {
    schema_version: 1,
    message_type: "hello",
    last_stream_id: cursor.streamId,
    last_applied_sequence_number: cursor.lastAppliedSequenceNumber,
  };
}

function viewFromSnapshot(snapshot: GameSnapshot, localReceivedAtMs: number): GameView {
  return {
    session: snapshot.session,
    round: snapshot.round,
    leaderboard: snapshot.leaderboard,
    recentComments: snapshot.recent_comments.slice(-MAX_RECENT_COMMENTS),
    voice: snapshot.voice,
    connectors: snapshot.connectors,
    clock: { serverMonotonicMs: snapshot.server_monotonic_ms, localReceivedAtMs },
  };
}

/** Entity trong delta thay thế nguyên khối, không merge field. */
function applyDelta(view: GameView, delta: OverlayDelta, localReceivedAtMs: number): GameView {
  const clock = { serverMonotonicMs: delta.server_monotonic_ms, localReceivedAtMs };
  switch (delta.delta_type) {
    case "session_updated":
      return { ...view, clock, session: delta.payload.session };
    case "round_updated":
      return { ...view, clock, round: delta.payload.round };
    case "round_timer_updated": {
      const round = view.round;
      if (round === null || round.round_id !== delta.payload.round_id) return { ...view, clock };
      // Timer thay nguyên khối theo delta. Engine chịu trách nhiệm nhất quán round_state ↔ timer
      // (timer null ở countdown/accepting chỉ xảy ra cùng round_updated đổi state); Overlay không đoán.
      const updated = { ...round, timer: delta.payload.timer } as RoundView;
      return { ...view, clock, round: updated };
    }
    case "answer_stats_updated": {
      const round = view.round;
      if (round === null || round.round_id !== delta.payload.round_id) return { ...view, clock };
      return { ...view, clock, round: { ...round, answer_stats: delta.payload.answer_stats } };
    }
    case "comment_added": {
      const comment = delta.payload.comment;
      if (view.recentComments.some((existing) => existing.comment_id === comment.comment_id)) return { ...view, clock };
      return { ...view, clock, recentComments: [...view.recentComments, comment].slice(-MAX_RECENT_COMMENTS) };
    }
    case "leaderboard_updated":
      return { ...view, clock, leaderboard: delta.payload.leaderboard };
    case "voice_updated":
      return { ...view, clock, voice: delta.payload.voice };
    case "connector_status_updated": {
      const connector = delta.payload.connector;
      const others = view.connectors.filter((existing) => existing.platform !== connector.platform);
      return { ...view, clock, connectors: [...others, connector] };
    }
    case "effect_triggered":
      return { ...view, clock };
  }
}

function resyncRequest(cursor: SyncCursor, reason: "sequence_gap" | "stream_changed" | "apply_failed"): StateSyncClientMessage {
  return {
    schema_version: 1,
    message_type: "resync_request",
    last_stream_id: cursor.streamId,
    last_applied_sequence_number: cursor.lastAppliedSequenceNumber,
    resync_reason: reason,
  };
}

/** Effect mới (chưa từng thấy effect_id) của delta; snapshot không bao giờ chứa effect. */
function collectEffect(state: OverlayState, delta: OverlayDelta): { effects: EffectView[]; seen: readonly string[] } {
  if (delta.delta_type !== "effect_triggered") return { effects: [], seen: state.seenEffectIds };
  const effect = delta.payload.effect;
  if (state.seenEffectIds.includes(effect.effect_id)) return { effects: [], seen: state.seenEffectIds };
  return { effects: [effect], seen: [...state.seenEffectIds, effect.effect_id].slice(-MAX_REMEMBERED_EFFECTS) };
}

export function applyStreamMessage(state: OverlayState, message: StreamMessage, localReceivedAtMs: number): Transition {
  const decision = decideSyncAction(state.cursor, message);
  switch (decision.action) {
    case "apply_snapshot":
      if (message.message_type !== "snapshot") break;
      return {
        state: { ...state, cursor: decision.cursor, view: viewFromSnapshot(message, localReceivedAtMs) },
        outgoing: null,
        newEffects: [],
        voice: { job: message.voice.current_job, source: "snapshot" },
      };
    case "apply_delta": {
      if (message.message_type !== "delta" || state.view === null) break;
      const { effects, seen } = collectEffect(state, message);
      return {
        state: { cursor: decision.cursor, view: applyDelta(state.view, message, localReceivedAtMs), seenEffectIds: seen },
        outgoing: null,
        newEffects: effects,
        voice: message.delta_type === "voice_updated" ? { job: message.payload.voice.current_job, source: "delta" } : null,
      };
    }
    case "request_resync":
      if (decision.cursor === null || decision.resyncReason === undefined) break;
      return { state: { ...state, cursor: decision.cursor }, outgoing: resyncRequest(decision.cursor, decision.resyncReason), newEffects: [], voice: null };
    case "ignore_duplicate":
    case "await_snapshot":
      return { state: { ...state, cursor: decision.cursor }, outgoing: null, newEffects: [], voice: null };
  }
  return { state, outgoing: null, newEffects: [], voice: null };
}

/** Message không qua validator: không đoán, xin snapshot lại nếu đang có stream. */
export function rejectInvalidMessage(state: OverlayState): Transition {
  const cursor = state.cursor;
  if (cursor === null || cursor.isAwaitingSnapshot) return { state, outgoing: null, newEffects: [], voice: null };
  const awaiting = { ...cursor, isAwaitingSnapshot: true };
  return { state: { ...state, cursor: awaiting }, outgoing: resyncRequest(cursor, "apply_failed"), newEffects: [], voice: null };
}
