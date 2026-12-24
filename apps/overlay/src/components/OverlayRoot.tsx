import type { ActiveEffect } from "../effects/effectScheduler.ts";
import type { ConnectionStatus } from "../sync/connection.ts";
import type { GameView } from "../sync/overlayState.ts";
import { AnswerClock } from "./AnswerClock.tsx";
import { ChatFeed } from "./ChatFeed.tsx";
import { EffectLayer } from "./EffectLayer.tsx";
import { HeaderBar } from "./HeaderBar.tsx";
import { LeaderboardPanel } from "./LeaderboardPanel.tsx";
import { QuestionPanel } from "./QuestionPanel.tsx";
import { RoundStatus } from "./RoundStatus.tsx";
import { SessionPanel } from "./SessionPanel.tsx";
import { type FrameClock, browserFrameClock } from "./TimerBar.tsx";

interface OverlayRootProps {
  readonly view: GameView | null;
  readonly connection: ConnectionStatus;
  readonly effects?: readonly ActiveEffect[];
  readonly frameClock?: FrameClock;
}

const CONNECTION_LABELS: Record<Exclude<ConnectionStatus, "connected">, string> = {
  connecting: "Đang kết nối Live Quiz Studio…",
  reconnecting: "Mất kết nối, đang kết nối lại…",
  stopped: "Overlay đã dừng",
};

/** Câu hỏi của vòng hiện tại, hoặc nội dung chờ/tạm dừng/kết thúc khi không có vòng. */
function StageContent({ view }: { readonly view: GameView }) {
  const { round, session } = view;
  if (round !== null) {
    // key theo vòng: câu mới là thẻ mới, nên animation vào sân chạy lại cho từng câu.
    return <QuestionPanel key={round.round_id} round={round} />;
  }
  return session === null ? null : <SessionPanel session={session} leader={view.leaderboard.entries[0] ?? null} />;
}

/** Bố cục 9:16: header → câu hỏi → timer → chat → leaderboard → quà tặng. Chỉ render state. */
export function OverlayRoot({ view, connection, effects = [], frameClock = browserFrameClock }: OverlayRootProps) {
  const round = view?.round ?? null;
  return (
    <main className="overlay">
      {connection !== "connected" && (
        <p className="overlay__banner" role="status">
          {CONNECTION_LABELS[connection]}
        </p>
      )}
      <header className="region region--header">
        {view?.session != null && <HeaderBar session={view.session} roundNumber={round?.round_number ?? null} />}
      </header>
      <div className="region region--question">{view !== null && <StageContent view={view} />}</div>
      <div className="region region--timer">
        {round?.timer != null && view !== null && (
          <AnswerClock timer={round.timer} clock={view.clock} question={round.question} answerCount={round.answer_stats.accepted_comment_count} frameClock={frameClock} />
        )}
        {round !== null && <RoundStatus roundState={round.round_state} result={round.result} choices={round.question.choices} />}
      </div>
      <div className="region region--chat">{view !== null && <ChatFeed comments={view.recentComments} />}</div>
      <div className="region region--leaderboard">
        {view !== null && <LeaderboardPanel leaderboard={view.leaderboard} roundWinner={round?.result?.winner?.participant ?? null} />}
      </div>
      <footer className="region region--gifts">
        {view?.voice.is_ai_voice_enabled === true && <span className="disclosure">Giọng đọc do AI tạo</span>}
      </footer>
      <EffectLayer effects={effects} />
    </main>
  );
}
