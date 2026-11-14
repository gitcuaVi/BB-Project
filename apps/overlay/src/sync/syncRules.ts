/**
 * Quy tắc apply snapshot/delta (contracts README, "Quy tắc đồng bộ"). Cùng hành vi với reference
 * implementation contracts/tests/state-sync-rules.ts và được kiểm bằng cùng scenario fixtures.
 */
import type { ResyncReason, StreamMessage } from "../contract/types.ts";

export type SyncAction = "apply_snapshot" | "apply_delta" | "ignore_duplicate" | "request_resync" | "await_snapshot";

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
