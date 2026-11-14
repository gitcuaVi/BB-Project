import { useEffect, useLayoutEffect, useState } from "react";
import { OverlayRoot } from "./components/OverlayRoot.tsx";
import { SAFE_AREA_PRESETS, STAGE_HEIGHT, STAGE_WIDTH, parseSafeAreaPreset, stageScale } from "./layout/stage.ts";
import { type ConnectionStatus, OverlayConnection, browserSocket, overlaySocketUrl } from "./sync/connection.ts";
import type { GameView } from "./sync/overlayState.ts";

function useStageScale(): number {
  const [scale, setScale] = useState(() => stageScale(window.innerWidth, window.innerHeight));
  useLayoutEffect(() => {
    const update = () => setScale(stageScale(window.innerWidth, window.innerHeight));
    window.addEventListener("resize", update);
    return () => window.removeEventListener("resize", update);
  }, []);
  return scale;
}

export function App() {
  const scale = useStageScale();
  const [view, setView] = useState<GameView | null>(null);
  const [connection, setConnection] = useState<ConnectionStatus>("connecting");
  const url = overlaySocketUrl(window.location);
  const safeArea = SAFE_AREA_PRESETS[parseSafeAreaPreset(new URLSearchParams(window.location.search).get("safe_area"))];

  useEffect(() => {
    if (url === null) return;
    const socketConnection = new OverlayConnection(
      url,
      {
        createSocket: browserSocket,
        now: () => performance.now(),
        setTimer: (callback, delay) => window.setTimeout(callback, delay),
        clearTimer: (handle) => window.clearTimeout(handle as number),
        random: Math.random,
      },
      {
        onState: (state, status) => {
          setView(state.view);
          setConnection(status);
        },
        // Effect/audio được phát ở 07.05; ở đây chỉ nhận để không mất effect_id.
        onEffects: () => {},
      },
    );
    socketConnection.start();
    return () => socketConnection.stop();
  }, [url]);

  return (
    <div
      className="stage"
      style={{
        width: STAGE_WIDTH,
        height: STAGE_HEIGHT,
        transform: `scale(${scale})`,
        ["--safe-top" as string]: `${safeArea.top}px`,
        ["--safe-bottom" as string]: `${safeArea.bottom}px`,
        ["--safe-side" as string]: `${safeArea.side}px`,
      }}
    >
      {url === null ? (
        <p className="overlay__banner" role="alert">
          Thiếu token overlay. Hãy dán lại URL Browser Source từ Live Quiz Studio.
        </p>
      ) : (
        <OverlayRoot view={view} connection={connection} />
      )}
    </div>
  );
}
