import type { ActiveEffect } from "../effects/effectScheduler.ts";
import { displayName } from "../text/displayName.ts";

const LABELS = {
  round_started: "Bắt đầu!",
  time_up: "Hết giờ!",
  correct_answer: "Chính xác!",
  winner_revealed: "Nhanh nhất!",
  gift_received: "Cảm ơn!",
} as const;

/** Lớp effect phía trên layout; chỉ hiển thị, không ảnh hưởng state game. Mới nhất đứng đầu, ở góc phải. */
export function EffectLayer({ effects }: { readonly effects: readonly ActiveEffect[] }) {
  return (
    <div className="effects" aria-live="polite">
      {[...effects].reverse().map(({ effect }) => (
        <div key={effect.effect_id} className={`effect effect--${effect.effect_type}`}>
          <span className="effect__label">{LABELS[effect.effect_type]}</span>
          {effect.participant !== undefined && <span className="effect__name">{displayName(effect.participant)}</span>}
          {effect.gift !== undefined && (
            <span className="effect__gift">
              {effect.gift.gift_name} ×{effect.gift.gift_count}
            </span>
          )}
        </div>
      ))}
    </div>
  );
}
