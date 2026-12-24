import { type CSSProperties, useEffect, useState } from "react";
import type { TimerView } from "../contract/types.ts";
import type { ClockAnchor } from "../sync/overlayState.ts";
import { displaySeconds, remainingFraction, remainingMs, timerTicks } from "../timer/deadline.ts";

export interface FrameClock {
  readonly now: () => number;
  readonly requestFrame: (callback: () => void) => number;
  readonly cancelFrame: (handle: number) => void;
}

interface TimerBarProps {
  readonly timer: TimerView;
  readonly clock: ClockAnchor;
  readonly frameClock?: FrameClock;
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
export function TimerBar({ timer, clock, frameClock = browserFrameClock }: TimerBarProps) {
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
  const seconds = displaySeconds(left);
  const isUrgent = timer.phase === "accepting_answers" && left > 0 && left <= 3_000;
  return (
    <div
      className={`timer timer--${timer.phase}${isUrgent ? " timer--urgent" : ""}${left === 0 ? " timer--expired" : ""}`}
      role="timer"
      aria-label={timer.phase === "countdown" ? "Chuẩn bị" : "Thời gian còn lại"}
    >
      {/* key theo giây: số mới là phần tử mới nên animation nhịp giây chạy lại. */}
      <span key={seconds} className={`timer__seconds${seconds >= 100 ? " timer__seconds--long" : ""}`}>{seconds}</span>
      <div className="timer__track" style={{ "--timer-ticks": timerTicks(timer) } as CSSProperties}>
        <div className="timer__fill" style={{ transform: `translateX(${(fraction - 1) * 100}%)` }} />
      </div>
    </div>
  );
}
