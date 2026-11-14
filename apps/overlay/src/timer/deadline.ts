/**
 * Timer dựa trên deadline tuyệt đối của Engine: thời gian còn lại tính lại từ đồng hồ local mỗi
 * frame, không trừ dần một biến đếm. Browser throttling chỉ làm khung hình thưa, không làm lệch.
 */
import type { TimerView } from "../contract/types.ts";
import type { ClockAnchor } from "../sync/overlayState.ts";

/** Ước lượng monotonic time của server tại `localNowMs`. */
export function estimateServerNowMs(clock: ClockAnchor, localNowMs: number): number {
  return clock.serverMonotonicMs + (localNowMs - clock.localReceivedAtMs);
}

export function remainingMs(timer: TimerView, clock: ClockAnchor, localNowMs: number): number {
  return Math.max(0, timer.ends_at_monotonic_ms - estimateServerNowMs(clock, localNowMs));
}

/** Tỉ lệ thời gian còn lại trong [0, 1]. */
export function remainingFraction(timer: TimerView, clock: ClockAnchor, localNowMs: number): number {
  const total = timer.ends_at_monotonic_ms - timer.starts_at_monotonic_ms;
  if (total <= 0) return 0;
  return Math.min(1, remainingMs(timer, clock, localNowMs) / total);
}

/** Số giây hiển thị, làm tròn lên để "1" còn hiện tới khi thật sự hết giờ. */
export function displaySeconds(milliseconds: number): number {
  return Math.ceil(milliseconds / 1000);
}
