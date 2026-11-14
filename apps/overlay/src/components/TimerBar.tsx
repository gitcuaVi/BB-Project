import { useEffect, useState } from "react";
import type { TimerView } from "../contract/types.ts";
import type { ClockAnchor } from "../sync/overlayState.ts";
import { displaySeconds, remainingFraction, remainingMs } from "../timer/deadline.ts";

export interface FrameClock {
  readonly now: () => number;
  readonly requestFrame: (callback: () => void) => number;
  readonly cancelFrame: (handle: number) => void;
}

export const browserFrameClock: FrameClock = {
  now: () => performance.now(),
  requestFrame: (callback) => requestAnimationFrame(callback),
  cancelFrame: (handle) => cancelAnimationFrame(handle),
};

/**
 * Chỉ component này rerender mỗi frame; phần còn lại của overlay không bị ảnh hưởng.
 * Thời gian còn lại luôn tính từ deadline + đồng hồ local, không đếm lùi tích lũy.
 */
export function TimerBar({ timer, clock, frameClock = browserFrameClock }: {
  readonly timer: TimerView;
  readonly clock: ClockAnchor;
  readonly frameClock?: FrameClock;
}) {
  const [localNow, setLocalNow] = useState(() => frameClock.now());

  useEffect(() => {
    let handle = 0;
    const tick = () => {
      setLocalNow(frameClock.now());
      handle = frameClock.requestFrame(tick);
    };
    handle = frameClock.requestFrame(tick);
    return () => frameClock.cancelFrame(handle);
  }, [frameClock]);

  const left = remainingMs(timer, clock, localNow);
  const fraction = remainingFraction(timer, clock, localNow);
  const isUrgent = timer.phase === "accepting_answers" && left > 0 && left <= 3_000;
  return (
    <div
      className={`timer timer--${timer.phase}${isUrgent ? " timer--urgent" : ""}${left === 0 ? " timer--expired" : ""}`}
      role="timer"
      aria-label={timer.phase === "countdown" ? "Chuẩn bị" : "Thời gian còn lại"}
    >
      <div className="timer__track">
        <div className="timer__fill" style={{ transform: `scaleX(${fraction})` }} />
      </div>
      <span className="timer__seconds">{displaySeconds(left)}</span>
    </div>
  );
}
