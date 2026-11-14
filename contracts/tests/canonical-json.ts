/**
 * RFC 8785 (JCS) canonicalization cho tập con JSON mà contract dùng: object, array, string,
 * boolean, null và số nguyên an toàn. Số thực bị từ chối để Rust/PHP không lệch format số.
 */
export function canonicalizeJson(value: unknown): string {
  if (value === null || typeof value === "boolean" || typeof value === "string") {
    return JSON.stringify(value);
  }
  if (typeof value === "number") {
    if (!Number.isSafeInteger(value)) {
      throw new Error(`Canonical JSON only supports safe integers, got ${value}`);
    }
    return String(value);
  }
  if (Array.isArray(value)) {
    return `[${value.map(canonicalizeJson).join(",")}]`;
  }
  if (typeof value === "object") {
    const entries = Object.entries(value as Record<string, unknown>)
      .filter(([, member]) => member !== undefined)
      .sort(([left], [right]) => compareUtf16(left, right));
    return `{${entries.map(([key, member]) => `${JSON.stringify(key)}:${canonicalizeJson(member)}`).join(",")}}`;
  }
  throw new Error(`Unsupported JSON value type: ${typeof value}`);
}

/** JCS sắp key theo UTF-16 code unit, đúng với so sánh chuỗi mặc định của JavaScript. */
function compareUtf16(left: string, right: string): number {
  if (left < right) return -1;
  if (left > right) return 1;
  return 0;
}
