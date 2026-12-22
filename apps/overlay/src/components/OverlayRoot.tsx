import type { ConnectionStatus } from "../sync/connection.ts";
import type { GameView } from "../sync/overlayState.ts";
import { type FrameClock, TimerBar, browserFrameClock } from "./TimerBar.tsx";
import { QuestionPanel } from "./QuestionPanel.tsx";
import { RoundStatus } from "./RoundStatus.tsx";
import { ChatFeed } from "./ChatFeed.tsx";
import { LeaderboardPanel } from "./LeaderboardPanel.tsx";
import { EffectLayer } from "./EffectLayer.tsx";
import type { ActiveEffect } from "../effects/effectScheduler.ts";

const CONNECTION_LABELS: Record<Exclude<ConnectionStatus, "connected">, string> = {
  connecting: "Đang kết nối Live Quiz Studio…",
  reconnecting: "Mất kết nối, đang kết nối lại…",
  stopped: "Overlay đã dừng",
};

/** Bố cục 9:16: header → câu hỏi → timer → chat → leaderboard → quà tặng. Chỉ render state. */
export function OverlayRoot({ view, connection, effects = [], frameClock = browserFrameClock }: {
  readonly view: GameView | null;
  readonly connection: ConnectionStatus;
  readonly effects?: readonly ActiveEffect[];
  readonly frameClock?: FrameClock;
}) {
  const round = view?.round ?? null;
  return (
    <main className="overlay">
      {connection !== "connected" && (
        <p className="overlay__banner" role="status">
          {CONNECTION_LABELS[connection]}
        </p>
      )}
      <header className="region region--header">
        {view?.session != null && (
          <>
            <span className="header__title">{view.session.game_pack.title}</span>
            {round !== null && (
              <span className="header__round">
                Câu {round.round_number}
                {view.session.total_questions_count !== undefined ? `/${view.session.total_questions_count}` : ""}
              </span>
            )}
          </>
        )}
      </header>
      <div className="region region--question">
        {round !== null && <QuestionPanel question={round.question} roundState={round.round_state} />}
      </div>
      <div className="region region--timer">
        {round?.timer != null && view !== null && <TimerBar timer={round.timer} clock={view.clock} frameClock={frameClock} />}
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
