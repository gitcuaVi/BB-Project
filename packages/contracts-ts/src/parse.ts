import type { GeneratedValidator } from "./generated/validators.js";

export type ContractParseResult<T> = { readonly ok: true; readonly value: T } | { readonly ok: false; readonly reason: string };

/** Chạy validator sinh từ schema; chỉ khi hợp lệ mới trả về dữ liệu với kiểu `T`. */
export function parseContract<T>(validator: GeneratedValidator, data: unknown): ContractParseResult<T> {
  if (validator(data)) return { ok: true, value: data as T };
  const first = validator.errors?.[0];
  return { ok: false, reason: first === undefined ? "schema validation failed" : `${first.instancePath || "/"} ${first.message ?? "invalid"}` };
}
