/**
 * Reference implementation của quy tắc apply snapshot/delta (contracts README, mục "Quy tắc đồng bộ").
 * Chỉ dùng để kiểm chứng scenario fixtures; Overlay/Control UI tự implement và chạy cùng scenarios.
 */

export type SyncAction =
  | "apply_snapshot"
  | "apply_delta"
  | "ignore_duplicate"
  | "request_resync"
  | "await_snapshot";

export type ResyncReason = "sequence_gap" | "stream_changed";

export interface StreamMessage {
  readonly message_type: "snapshot" | "delta";
  readonly stream_id: string;
  readonly sequence_number: number;
}

export interface SyncCursor {
  readonly streamId: string;
  readonly lastAppliedSequenceNumber: number;
  /** true sau khi đã gửi resync_request: bỏ qua delta tới khi nhận snapshot. */
  readonly isAwaitingSnapshot: boolean;
}

export interface SyncDecision {
  readonly action: SyncAction;
  readonly resyncReason?: ResyncReason;
  readonly cursor: SyncCursor | null;
}

export function decideSyncAction(cursor: SyncCursor | null, message: StreamMessage): SyncDecision {
  if (message.message_type === "snapshot") {
    return {
      action: "apply_snapshot",
      cursor: { streamId: message.stream_id, lastAppliedSequenceNumber: message.sequence_number, isAwaitingSnapshot: false },
    };
  }
  if (cursor === null || cursor.isAwaitingSnapshot) {
    return { action: "await_snapshot", cursor };
  }
  if (message.stream_id !== cursor.streamId) {
    return { action: "request_resync", resyncReason: "stream_changed", cursor: { ...cursor, isAwaitingSnapshot: true } };
  }
  if (message.sequence_number <= cursor.lastAppliedSequenceNumber) {
    return { action: "ignore_duplicate", cursor };
  }
  if (message.sequence_number > cursor.lastAppliedSequenceNumber + 1) {
    return { action: "request_resync", resyncReason: "sequence_gap", cursor: { ...cursor, isAwaitingSnapshot: true } };
  }
  return { action: "apply_delta", cursor: { ...cursor, lastAppliedSequenceNumber: message.sequence_number } };
}
