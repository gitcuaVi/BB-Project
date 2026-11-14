import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { type AudioOutput, createAudioElementOutput } from "./audio/audioOutput.ts";
import { type PlaybackCommand, type PlaybackState, initialPlaybackState, observeVoiceJob, playbackEnded } from "./audio/voicePlayback.ts";
import { OverlayRoot } from "./components/OverlayRoot.tsx";
import type { EffectView } from "./contract/types.ts";
import { type EffectSchedule, admitEffects, emptySchedule, nextExpiryMs, pruneEffects } from "./effects/effectScheduler.ts";
import { SAFE_AREA_PRESETS, STAGE_HEIGHT, STAGE_WIDTH, parseSafeAreaPreset, stageScale } from "./layout/stage.ts";
import { type ConnectionStatus, OverlayConnection, browserSocket, overlaySocketUrl } from "./sync/connection.ts";
import type { GameView, VoiceObservation } from "./sync/overlayState.ts";

function useStageScale(): number {
  const [scale, setScale] = useState(() => stageScale(window.innerWidth, window.innerHeight));
  useLayoutEffect(() => {
    const update = () => setScale(stageScale(window.innerWidth, window.innerHeight));
    window.addEventListener("resize", update);
    return () => window.removeEventListener("resize", update);
  }, []);
  return scale;
}

/** Effect một lần: admit với cooldown, tự gỡ khi hết thời lượng. */
function useEffectSchedule(): [EffectSchedule, (effects: readonly EffectView[]) => void] {
  const [schedule, setSchedule] = useState<EffectSchedule>(emptySchedule);
  useEffect(() => {
    const expiry = nextExpiryMs(schedule);
    if (expiry === null) return;
    const timer = window.setTimeout(() => setSchedule((current) => pruneEffects(current, performance.now())), Math.max(0, expiry - performance.now()));
    return () => window.clearTimeout(timer);
  }, [schedule]);
  const admit = (effects: readonly EffectView[]) => setSchedule((current) => admitEffects(current, effects, performance.now()));
  return [schedule, admit];
}

/** Voice job: quyết định ở voicePlayback.ts, phát qua HTMLAudioElement. */
function useVoicePlayback(): (observation: VoiceObservation) => void {
  const playback = useRef<PlaybackState>(initialPlaybackState);
  const output = useRef<AudioOutput | null>(null);

  const apply = (transition: { readonly state: PlaybackState; readonly commands: readonly PlaybackCommand[] }) => {
    playback.current = transition.state;
    for (const command of transition.commands) {
      if (command.kind === "start") output.current?.start(command.jobId);
      else output.current?.stop(command.jobId);
    }
  };
  const applyRef = useRef(apply);
  useLayoutEffect(() => {
    applyRef.current = apply;
  });

  useEffect(() => {
    output.current = createAudioElementOutput((jobId) => applyRef.current(playbackEnded(playback.current, jobId)));
    return () => {
      output.current?.dispose();
      output.current = null;
    };
  }, []);

  return (observation) => apply(observeVoiceJob(playback.current, observation.job, observation.source));
}

export function App() {
  const scale = useStageScale();
  const [view, setView] = useState<GameView | null>(null);
  const [connection, setConnection] = useState<ConnectionStatus>("connecting");
  const [effects, admitNewEffects] = useEffectSchedule();
  const observeVoice = useVoicePlayback();
  const handlers = useRef({ admitNewEffects, observeVoice });
  useLayoutEffect(() => {
    handlers.current = { admitNewEffects, observeVoice };
  });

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
        onEffects: (newEffects) => handlers.current.admitNewEffects(newEffects),
        onVoice: (observation) => handlers.current.observeVoice(observation),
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
        <OverlayRoot view={view} connection={connection} effects={effects.active} />
      )}
    </div>
  );
}
