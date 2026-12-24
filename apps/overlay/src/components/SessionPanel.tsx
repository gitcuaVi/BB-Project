import type { LeaderboardEntry, SessionView } from "../contract/types.ts";
import { displayName } from "../text/displayName.ts";
import { Avatar } from "./Avatar.tsx";

interface SessionPanelProps {
  readonly session: SessionView;
  /** Người đứng đầu theo thứ tự Engine gửi; null khi chưa ai có điểm. */
  readonly leader: LeaderboardEntry | null;
}

/** Nội dung khi không có vòng nào: chờ câu tiếp theo, tạm dừng hoặc kết thúc (ADR 0013). */
export function SessionPanel({ session, leader }: SessionPanelProps) {
  switch (session.session_state) {
    case "active": {
      const isFirstQuestion = session.completed_rounds_count === 0;
      return (
        <section className="notice" aria-live="polite">
          <p className="notice__title">{isFirstQuestion ? "Trò chơi sắp bắt đầu" : "Câu tiếp theo sắp bắt đầu"}</p>
          <p className="notice__detail">Trả lời bằng cách gõ vào khung chat</p>
        </section>
      );
    }
    case "paused":
      return (
        <section className="notice notice--paused" aria-live="polite">
          <p className="notice__title">Tạm dừng</p>
          <p className="notice__detail">Điểm vẫn được giữ nguyên</p>
        </section>
      );
    case "completed":
    case "aborted":
      return (
        <section className="finale" aria-live="polite">
          <p className="finale__title">Kết thúc</p>
          {leader !== null && (
            <>
              <Avatar participant={leader.participant} size={168} />
              <p className="finale__name">{displayName(leader.participant)}</p>
              <p className="finale__score">Đứng đầu bảng xếp hạng với {leader.total_score.toLocaleString("vi-VN")} điểm</p>
            </>
          )}
          <p className="finale__thanks">Cảm ơn mọi người đã chơi!</p>
        </section>
      );
  }
}
