// Import theo subpath để bundle chỉ chứa validator của 3 schema Overlay dùng.
import { type ContractParseResult, parseContract } from "@live-quiz-studio/contracts-ts/parse";
import { validateGameSnapshot } from "@live-quiz-studio/contracts-ts/validators/game-snapshot.js";
import { validateOverlayDelta } from "@live-quiz-studio/contracts-ts/validators/overlay-delta.js";
import { validateStateSyncClientMessage } from "@live-quiz-studio/contracts-ts/validators/state-sync-client-message.js";
import type { GameSnapshot, OverlayDelta, StateSyncClientMessage, StreamMessage } from "./types.ts";

export type ParseResult<T> = ContractParseResult<T>;

/** Message server → client đi qua validator sinh từ schema trước khi được dùng như `StreamMessage`. */
export function parseStreamMessage(raw: string): ParseResult<StreamMessage> {
  let data: unknown;
  try {
    data = JSON.parse(raw);
  } catch {
    return { ok: false, reason: "invalid JSON" };
  }
  const messageType = typeof data === "object" && data !== null ? (data as { message_type?: unknown }).message_type : undefined;
  if (messageType === "snapshot") return parseContract<GameSnapshot>(validateGameSnapshot, data);
  if (messageType === "delta") return parseContract<OverlayDelta>(validateOverlayDelta, data);
  return { ok: false, reason: "unknown message_type" };
}

/** Kiểm tra message overlay gửi lên trước khi gửi (bắt lỗi lập trình sớm). */
export function isValidClientMessage(message: StateSyncClientMessage): boolean {
  return validateStateSyncClientMessage(message);
}
