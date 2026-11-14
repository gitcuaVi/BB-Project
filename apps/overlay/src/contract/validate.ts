import type { StateSyncClientMessage, StreamMessage } from "./types.ts";
import {
  type GeneratedValidator,
  validateGameSnapshot,
  validateOverlayDelta,
  validateStateSyncClientMessage,
} from "./validators.generated.js";

export type ParseResult<T> = { readonly ok: true; readonly value: T } | { readonly ok: false; readonly reason: string };

function describeErrors(validator: GeneratedValidator): string {
  const first = validator.errors?.[0];
  return first === undefined ? "schema validation failed" : `${first.instancePath || "/"} ${first.message ?? "invalid"}`;
}

/** Message server → client đi qua validator sinh từ schema trước khi được dùng như `StreamMessage`. */
export function parseStreamMessage(raw: string): ParseResult<StreamMessage> {
  let data: unknown;
  try {
    data = JSON.parse(raw);
  } catch {
    return { ok: false, reason: "invalid JSON" };
  }
  const messageType = typeof data === "object" && data !== null ? (data as { message_type?: unknown }).message_type : undefined;
  const validator = messageType === "snapshot" ? validateGameSnapshot : messageType === "delta" ? validateOverlayDelta : undefined;
  if (validator === undefined) {
    return { ok: false, reason: "unknown message_type" };
  }
  return validator(data) ? { ok: true, value: data as StreamMessage } : { ok: false, reason: describeErrors(validator) };
}

/** Kiểm tra message overlay gửi lên trước khi gửi (bắt lỗi lập trình sớm). */
export function isValidClientMessage(message: StateSyncClientMessage): boolean {
  return validateStateSyncClientMessage(message);
}
