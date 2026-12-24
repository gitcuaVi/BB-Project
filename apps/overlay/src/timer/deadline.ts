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

/** Số vạch chia trên thanh thời gian: một vạch mỗi giây, hoặc mỗi 5 giây khi vòng dài hơn 30 giây. */
export function timerTicks(timer: TimerView): number {
  const seconds = (timer.ends_at_monotonic_ms - timer.starts_at_monotonic_ms) / 1000;
  return Math.max(1, Math.round(seconds <= 30 ? seconds : seconds / 5));
}

/** Số giây hiển thị, làm tròn lên để "1" còn hiện tới khi thật sự hết giờ. */
export function displaySeconds(milliseconds: number): number {
  return Math.ceil(milliseconds / 1000);
}
