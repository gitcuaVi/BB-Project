import { expect, test } from "vitest";
import { createTestTone } from "../src/diagnostics/tone";

test("diagnostic WAV is short, quiet and fades to silence", () => {
  const buffer = createTestTone();
  const view = new DataView(buffer);
  expect(view.getUint16(20, true)).toBe(1);
  expect(view.getUint16(22, true)).toBe(1);
  const dataLength = view.getUint32(40, true);
  expect(dataLength).toBe(buffer.byteLength - 44);
  expect(dataLength / view.getUint32(28, true)).toBe(0.8);
  expect(view.getInt16(44, true)).toBe(0);
  expect(view.getInt16(buffer.byteLength - 2, true)).toBe(0);
  let peak = 0;
  for (let offset = 44; offset < buffer.byteLength; offset += 2) {
    peak = Math.max(peak, Math.abs(view.getInt16(offset, true)));
  }
  expect(peak).toBeGreaterThan(3000);
  expect(peak).toBeLessThan(4000);
});
