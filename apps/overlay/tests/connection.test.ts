import { describe, expect, it } from "vitest";
import { type ConnectionEnvironment, type ConnectionStatus, OverlayConnection, type SocketLike, overlaySocketUrl, reconnectDelayMs } from "../src/sync/connection.ts";
import type { OverlayState } from "../src/sync/overlayState.ts";
import { validSnapshot } from "./fixtures.ts";

class FakeSocket implements SocketLike {
  readonly sent: unknown[] = [];
  isClosed = false;
  onopen: (() => void) | null = null;
  onmessage: ((event: { readonly data: unknown }) => void) | null = null;
  onclose: (() => void) | null = null;
  onerror: (() => void) | null = null;

  constructor(readonly url: string) {}

  send(data: string): void {
    this.sent.push(JSON.parse(data));
  }

  close(): void {
    if (this.isClosed) return;
    this.isClosed = true;
    this.onclose?.();
  }

  serverSends(message: unknown): void {
    this.onmessage?.({ data: JSON.stringify(message) });
  }
}

function harness() {
  const sockets: FakeSocket[] = [];
  const timers: { callback: () => void; delay: number; isCleared: boolean }[] = [];
  const statuses: ConnectionStatus[] = [];
  let latest: OverlayState | null = null;
  const environment: ConnectionEnvironment = {
    createSocket: (url) => {
      const socket = new FakeSocket(url);
      sockets.push(socket);
      return socket;
    },
    now: () => 1_000,
    setTimer: (callback, delay) => {
      const timer = { callback, delay, isCleared: false };
      timers.push(timer);
      return timer;
    },
    clearTimer: (handle) => {
      (handle as { isCleared: boolean }).isCleared = true;
    },
    random: () => 0,
  };
  const connection = new OverlayConnection("ws://127.0.0.1:17860/ws/overlay?token=t", environment, {
    onState: (state, status) => {
      latest = state;
      statuses.push(status);
    },
    onEffects: () => {},
  });
  return { connection, sockets, timers, statuses, state: () => latest };
}

describe("overlay connection", () => {
  it("builds the socket URL from the overlay token and refuses to connect without one", () => {
    expect(overlaySocketUrl({ protocol: "http:", host: "127.0.0.1:17860", search: "?token=a b", hash: "" })).toBe(
      "ws://127.0.0.1:17860/ws/overlay?token=a%20b",
    );
    expect(overlaySocketUrl({ protocol: "http:", host: "127.0.0.1:17860", search: "", hash: "" })).toBeNull();
  });

  it("connects a preview using its fragment credential", () => {
    expect(overlaySocketUrl({ protocol: "http:", host: "127.0.0.1:17860", search: "?token=obs", hash: "#preview=viewer" })).toBe(
      "ws://127.0.0.1:17860/ws/overlay?token=viewer",
    );
  });

  it("uses exponential backoff capped at 10 seconds with bounded jitter", () => {
    expect([0, 1, 2, 3, 4, 5, 10].map((attempt) => reconnectDelayMs(attempt, 0))).toEqual([500, 1_000, 2_000, 4_000, 8_000, 10_000, 10_000]);
    expect(reconnectDelayMs(1, 0.999)).toBeGreaterThanOrEqual(800);
  });

  it("sends hello on open and hello with cursor after reconnecting", () => {
    const { connection, sockets, timers, state } = harness();
    connection.start();
    const first = sockets[0];
    if (first === undefined) throw new Error("socket expected");
    first.onopen?.();
    expect(first.sent).toEqual([{ schema_version: 1, message_type: "hello" }]);

    const snapshot = validSnapshot("round-accepting-answers") as { stream_id: string; sequence_number: number };
    first.serverSends(snapshot);
    expect(state()?.view?.round?.round_state).toBe("accepting_answers");

    first.close();
    expect(timers.map((timer) => timer.delay)).toEqual([500]);
    timers[0]?.callback();
    const second = sockets[1];
    if (second === undefined) throw new Error("reconnect socket expected");
    second.onopen?.();
    expect(second.sent).toEqual([
      { schema_version: 1, message_type: "hello", last_stream_id: snapshot.stream_id, last_applied_sequence_number: snapshot.sequence_number },
    ]);
    expect(state()?.view?.round?.round_state).toBe("accepting_answers");
  });

  it("asks for a snapshot when the server sends a message that fails validation", () => {
    const { connection, sockets } = harness();
    connection.start();
    const socket = sockets[0];
    if (socket === undefined) throw new Error("socket expected");
    socket.onopen?.();
    socket.serverSends(validSnapshot("round-accepting-answers"));
    socket.serverSends({ message_type: "delta", nonsense: true });
    expect(socket.sent.at(-1)).toMatchObject({ message_type: "resync_request", resync_reason: "apply_failed" });
  });

  it("stops reconnecting after stop()", () => {
    const { connection, sockets, timers, statuses } = harness();
    connection.start();
    sockets[0]?.close();
    connection.stop();
    expect(timers[0]?.isCleared).toBe(true);
    expect(statuses.at(-1)).toBe("stopped");
    expect(sockets).toHaveLength(1);
  });
});
