import type { ActiveEffect } from "../effects/effectScheduler.ts";

const LABELS = {
  round_started: "Bắt đầu!",
  time_up: "Hết giờ!",
  correct_answer: "Chính xác!",
  winner_revealed: "Nhanh nhất!",
  gift_received: "Cảm ơn quà tặng!",
} as const;

/** Lớp effect phía trên layout; chỉ hiển thị, không ảnh hưởng state game. */
export function EffectLayer({ effects }: { readonly effects: readonly ActiveEffect[] }) {
  return (
    <div className="effects" aria-live="polite">
      {effects.map(({ effect }) => (
        <div key={effect.effect_id} className={`effect effect--${effect.effect_type}`}>
          <span className="effect__label">{LABELS[effect.effect_type]}</span>
          {effect.participant !== undefined && <span className="effect__name">{effect.participant.display_name}</span>}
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
