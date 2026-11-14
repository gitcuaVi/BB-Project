import { describe, expect, it } from "vitest";
import type { TimerView } from "../src/contract/types.ts";
import { displaySeconds, estimateServerNowMs, remainingFraction, remainingMs } from "../src/timer/deadline.ts";

const timer: TimerView = { phase: "accepting_answers", starts_at_monotonic_ms: 5_000_000, ends_at_monotonic_ms: 5_010_000 };
// Message tới lúc server = 5.002.000 và local performance.now() = 200.
const clock = { serverMonotonicMs: 5_002_000, localReceivedAtMs: 200 };

describe("deadline-based timer", () => {
  it("anchors server time to the local clock at receive time", () => {
    expect(estimateServerNowMs(clock, 200)).toBe(5_002_000);
    expect(estimateServerNowMs(clock, 1_200)).toBe(5_003_000);
  });

  it("computes remaining time from the absolute deadline", () => {
    expect(remainingMs(timer, clock, 200)).toBe(8_000);
    expect(remainingFraction(timer, clock, 200)).toBeCloseTo(0.8);
    expect(remainingMs(timer, clock, 8_200)).toBe(0);
    expect(remainingMs(timer, clock, 60_000)).toBe(0);
  });

  it("stays exact after the browser throttles frames for a while", () => {
    // Không có frame nào trong 5 giây (tab nền / OBS throttle): lần vẽ kế tiếp vẫn đúng.
    const frames = [200, 216, 5_216, 5_232];
    expect(frames.map((now) => remainingMs(timer, clock, now))).toEqual([8_000, 7_984, 2_984, 2_968]);
  });

  it("rounds displayed seconds up so 1 stays visible until time is really up", () => {
    expect([10_000, 9_001, 9_000, 1, 0].map(displaySeconds)).toEqual([10, 10, 9, 1, 0]);
  });
});
