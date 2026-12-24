import type { LeaderboardEntry, LeaderboardView, Participant } from "../contract/types.ts";
import { displayName } from "../text/displayName.ts";
import { Avatar } from "./Avatar.tsx";

interface LeaderboardPanelProps {
  readonly leaderboard: LeaderboardView;
  readonly roundWinner: Participant | null;
}

export const VISIBLE_LEADERBOARD_ENTRIES = 5;

const MEDALS: Readonly<Partial<Record<number, string>>> = {
  1: " leaderboard__rank--gold",
  2: " leaderboard__rank--silver",
  3: " leaderboard__rank--bronze",
};

function isSameParticipant(left: Participant, right: Participant): boolean {
  return left.platform === right.platform && left.platform_user_id === right.platform_user_id;
}

/** Hạng tăng so với lần cập nhật trước (rank nhỏ hơn = tốt hơn); người mới vào bảng thì không tính. */
export function hasMovedUp(entry: LeaderboardEntry): boolean {
  return entry.previous_rank !== undefined && entry.rank < entry.previous_rank;
}

/**
 * Top N theo đúng thứ tự Engine gửi (tie-break thuộc domain); Overlay không sắp xếp lại và
 * không tính điểm. Người thắng vòng vừa công bố và người vừa tăng hạng được làm nổi bật.
 */
export function LeaderboardPanel({ leaderboard, roundWinner }: LeaderboardPanelProps) {
  const entries = leaderboard.entries.slice(0, VISIBLE_LEADERBOARD_ENTRIES);
  if (entries.length === 0) return null;
  return (
    <ol className="leaderboard" aria-label="Bảng xếp hạng">
      {entries.map((entry) => {
        const isWinner = roundWinner !== null && isSameParticipant(entry.participant, roundWinner);
        const classes = ["leaderboard__row", isWinner ? "leaderboard__row--winner" : "", hasMovedUp(entry) ? "leaderboard__row--up" : ""];
        return (
          <li key={`${entry.participant.platform}:${entry.participant.platform_user_id}`} className={classes.filter(Boolean).join(" ")}>
            <span className={`leaderboard__rank${MEDALS[entry.rank] ?? ""}`}>{entry.rank}</span>
            <Avatar participant={entry.participant} size={48} />
            <span className="leaderboard__name">{displayName(entry.participant)}</span>
            {hasMovedUp(entry) && (
              <span className="leaderboard__trend" aria-label="tăng hạng">
                ▲
              </span>
            )}
            <span className="leaderboard__score">{entry.total_score.toLocaleString("vi-VN")}</span>
          </li>
        );
      })}
    </ol>
  );
}
