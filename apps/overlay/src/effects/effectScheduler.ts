/**
 * Lịch hiển thị effect một lần (correct_answer, gift...). Pure: thời gian do caller truyền vào.
 * - Dedup theo effect_id đã làm ở reducer; ở đây chặn spam bằng cooldown theo loại effect.
 * - Số effect đang hiển thị có giới hạn; quá giới hạn thì bỏ effect cũ nhất.
 */
import type { EffectView } from "../contract/types.ts";

type EffectType = EffectView["effect_type"];

/** Khoảng tối thiểu giữa hai effect cùng loại (ms). 0 = luôn hiển thị. */
export const EFFECT_COOLDOWN_MS: Readonly<Record<EffectType, number>> = {
  round_started: 0,
  time_up: 0,
  winner_revealed: 0,
  correct_answer: 400,
  gift_received: 1_500,
};

export const EFFECT_DURATION_MS: Readonly<Record<EffectType, number>> = {
  round_started: 1_200,
  time_up: 1_500,
  winner_revealed: 3_000,
  correct_answer: 900,
  gift_received: 2_500,
};

export const MAX_ACTIVE_EFFECTS = 4;

export interface ActiveEffect {
  readonly effect: EffectView;
  readonly startedAtMs: number;
  readonly endsAtMs: number;
}

export interface EffectSchedule {
  readonly active: readonly ActiveEffect[];
  readonly lastStartedAtMs: Readonly<Partial<Record<EffectType, number>>>;
  /** Số effect bị bỏ vì cooldown/giới hạn; dùng cho metric. */
  readonly droppedCount: number;
}

export const emptySchedule: EffectSchedule = { active: [], lastStartedAtMs: {}, droppedCount: 0 };

export function admitEffects(schedule: EffectSchedule, effects: readonly EffectView[], nowMs: number): EffectSchedule {
  let next = pruneEffects(schedule, nowMs);
  for (const effect of effects) {
    const type = effect.effect_type;
    const lastStarted = next.lastStartedAtMs[type];
    if (lastStarted !== undefined && nowMs - lastStarted < EFFECT_COOLDOWN_MS[type]) {
      next = { ...next, droppedCount: next.droppedCount + 1 };
      continue;
    }
    const started: ActiveEffect = { effect, startedAtMs: nowMs, endsAtMs: nowMs + EFFECT_DURATION_MS[type] };
    const active = [...next.active, started];
    const overflow = Math.max(0, active.length - MAX_ACTIVE_EFFECTS);
    next = {
      active: active.slice(overflow),
      lastStartedAtMs: { ...next.lastStartedAtMs, [type]: nowMs },
      droppedCount: next.droppedCount + overflow,
    };
  }
  return next;
}

export function pruneEffects(schedule: EffectSchedule, nowMs: number): EffectSchedule {
  const active = schedule.active.filter((item) => item.endsAtMs > nowMs);
  return active.length === schedule.active.length ? schedule : { ...schedule, active };
}

/** Thời điểm effect sớm nhất hết hạn, để caller hẹn giờ prune. */
export function nextExpiryMs(schedule: EffectSchedule): number | null {
  return schedule.active.reduce<number | null>((earliest, item) => (earliest === null || item.endsAtMs < earliest ? item.endsAtMs : earliest), null);
}
