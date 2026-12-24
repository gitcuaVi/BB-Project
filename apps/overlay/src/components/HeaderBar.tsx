import type { SessionView } from "../contract/types.ts";

interface HeaderBarProps {
  readonly session: SessionView;
  readonly roundNumber: number | null;
}

/** Tên bộ câu hỏi và vị trí của câu đang chơi. */
export function HeaderBar({ session, roundNumber }: HeaderBarProps) {
  const total = session.total_questions_count;
  return (
    <div className="header">
      <span className="header__title">{session.game_pack.title}</span>
      {roundNumber !== null && (
        <span className="header__round">
          Câu {roundNumber}
          {total !== undefined && <span className="header__total">/{total}</span>}
        </span>
      )}
    </div>
  );
}
