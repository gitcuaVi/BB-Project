import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { type AudioOutput, createAudioElementOutput } from "./audio/audioOutput.ts";
import { PlaybackAckSender } from "./audio/playbackAck.ts";
import { fetchVoiceArtifact, webCryptoSha256 } from "./audio/voiceArtifact.ts";
import { type PlaybackCommand, type PlaybackState, initialPlaybackState, observeVoiceJob, playbackEnded } from "./audio/voicePlayback.ts";
import { OverlayRoot } from "./components/OverlayRoot.tsx";
import type { EffectView } from "./contract/types.ts";
import { type EffectSchedule, admitEffects, emptySchedule, nextExpiryMs, pruneEffects } from "./effects/effectScheduler.ts";
import { SAFE_AREA_PRESETS, STAGE_HEIGHT, STAGE_WIDTH, parseSafeAreaPreset, stageScale } from "./layout/stage.ts";
import { type ConnectionStatus, OverlayConnection, browserSocket, overlayPreviewToken, overlaySocketUrl } from "./sync/connection.ts";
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

/** Token/client của Browser Source do Studio cấp trong URL; token chỉ dùng trong header/WebSocket. */
function overlayCredentials(search: string): { readonly token: string | null; readonly clientId: string | null } {
  const params = new URLSearchParams(search);
  const read = (name: string) => {
    const value = params.get(name);
    return value === null || value.length === 0 ? null : value;
  };
  return { token: read("token"), clientId: read("client") };
}

function createOutput(onEnded: (jobId: string) => void): AudioOutput | null {
  if (overlayPreviewToken(window.location.hash) !== null) return null;
  const { token, clientId } = overlayCredentials(window.location.search);
  if (token === null) return null;
  const fetcher = (url: string, init: RequestInit) => window.fetch(url, init);
  return createAudioElementOutput(onEnded, {
    loadArtifact: (jobId) => fetchVoiceArtifact(jobId, { fetch: fetcher, token, sha256: webCryptoSha256 }),
    // Không có client_id thì vẫn phát nhưng không ACK; Engine kết thúc job bằng timeout.
    acks: clientId === null ? null : new PlaybackAckSender({ fetch: fetcher, token, clientId, newEventId: () => crypto.randomUUID(), now: () => new Date() }),
    createObjectUrl: (blob) => URL.createObjectURL(blob),
    revokeObjectUrl: (url) => URL.revokeObjectURL(url),
    createAudio: () => new Audio(),
    target: window,
  });
}

/** Voice job: quyết định ở voicePlayback.ts, tải/kiểm/phát/ACK ở audioOutput.ts. */
function useVoicePlayback(currentSessionId: () => string | null): (observation: VoiceObservation) => void {
  const playback = useRef<PlaybackState>(initialPlaybackState);
  const output = useRef<AudioOutput | null>(null);
  const roundOfJob = useRef(new Map<string, string>());

  const apply = (transition: { readonly state: PlaybackState; readonly commands: readonly PlaybackCommand[] }) => {
    playback.current = transition.state;
    for (const command of transition.commands) {
      if (command.kind === "stop") {
        output.current?.stop(command.jobId);
        continue;
      }
      const sessionId = currentSessionId();
      const roundId = roundOfJob.current.get(command.jobId);
      const ack = sessionId === null || roundId === undefined ? null : { sessionId, roundId, voiceJobId: command.jobId };
      output.current?.start({ voiceJobId: command.jobId, ack });
    }
  };
  const applyRef = useRef(apply);
  useLayoutEffect(() => {
    applyRef.current = apply;
  });

  useEffect(() => {
    output.current = createOutput((jobId) => applyRef.current(playbackEnded(playback.current, jobId)));
    return () => {
      output.current?.dispose();
      output.current = null;
    };
  }, []);

  return (observation) => {
    const job = observation.job;
    if (job !== null) {
      const rounds = roundOfJob.current;
      rounds.set(job.voice_job_id, job.round_id);
      // Giữ map nhỏ: chỉ cần job gần đây đang chờ/đang phát.
      if (rounds.size > 100) {
        const oldest = rounds.keys().next().value;
        if (oldest !== undefined) rounds.delete(oldest);
      }
    }
    apply(observeVoiceJob(playback.current, job, observation.source));
  };
}

export function App() {
  const scale = useStageScale();
  const [view, setView] = useState<GameView | null>(null);
  const [connection, setConnection] = useState<ConnectionStatus>("connecting");
  const [effects, admitNewEffects] = useEffectSchedule();
  const viewRef = useRef<GameView | null>(null);
  useLayoutEffect(() => {
    viewRef.current = view;
  });
  const observeVoice = useVoicePlayback(() => viewRef.current?.session?.session_id ?? null);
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
