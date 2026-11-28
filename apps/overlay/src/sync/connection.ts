/**
 * Kết nối WebSocket tới Local API: handshake bằng overlay token, gửi `hello` kèm cursor sau mỗi
 * lần (re)connect, áp message qua reducer và reconnect với exponential backoff.
 */
import type { EffectView, StateSyncClientMessage } from "../contract/types.ts";
import { isValidClientMessage, parseStreamMessage } from "../contract/validate.ts";
import { type OverlayState, type VoiceObservation, applyStreamMessage, helloMessage, initialOverlayState, rejectInvalidMessage } from "./overlayState.ts";

export type ConnectionStatus = "connecting" | "connected" | "reconnecting" | "stopped";

/** Tập con của WebSocket mà connection cần; test truyền fake. */
export interface SocketLike {
  send(data: string): void;
  close(): void;
  onopen: (() => void) | null;
  onmessage: ((event: { readonly data: unknown }) => void) | null;
  onclose: (() => void) | null;
  onerror: (() => void) | null;
}

export interface ConnectionEnvironment {
  readonly createSocket: (url: string) => SocketLike;
  readonly now: () => number;
  readonly setTimer: (callback: () => void, delayMs: number) => unknown;
  readonly clearTimer: (handle: unknown) => void;
  /** [0, 1); inject để test deterministic. */
  readonly random: () => number;
}

export interface ConnectionListener {
  readonly onState: (state: OverlayState, status: ConnectionStatus) => void;
  readonly onEffects: (effects: readonly EffectView[]) => void;
  readonly onVoice?: (observation: VoiceObservation) => void;
}

/** Bọc WebSocket của trình duyệt thành `SocketLike`. */
export function browserSocket(url: string): SocketLike {
  const socket = new WebSocket(url);
  const adapter: SocketLike = {
    send: (data) => socket.send(data),
    close: () => socket.close(),
    onopen: null,
    onmessage: null,
    onclose: null,
    onerror: null,
  };
  socket.addEventListener("open", () => adapter.onopen?.());
  socket.addEventListener("message", (event) => adapter.onmessage?.({ data: event.data }));
  socket.addEventListener("close", () => adapter.onclose?.());
  socket.addEventListener("error", () => adapter.onerror?.());
  return adapter;
}

export const RECONNECT_INITIAL_DELAY_MS = 500;
export const RECONNECT_MAX_DELAY_MS = 10_000;

/** 500 ms × 2^attempt, tối đa 10 giây, trừ tối đa 20% jitter. */
export function reconnectDelayMs(attempt: number, random: number): number {
  const base = Math.min(RECONNECT_INITIAL_DELAY_MS * 2 ** Math.min(attempt, 16), RECONNECT_MAX_DELAY_MS);
  return Math.round(base - base * 0.2 * Math.min(Math.max(random, 0), 1));
}

export function overlayPreviewToken(hash: string): string | null {
  return new URLSearchParams(hash.slice(1)).get("preview") || null;
}

export function overlaySocketUrl(location: Pick<Location, "protocol" | "host" | "search" | "hash">): string | null {
  const token = overlayPreviewToken(location.hash) ?? new URLSearchParams(location.search).get("token");
  if (token === null || token.length === 0) return null;
  const scheme = location.protocol === "https:" ? "wss:" : "ws:";
  return `${scheme}//${location.host}/ws/overlay?token=${encodeURIComponent(token)}`;
}

export class OverlayConnection {
  private state: OverlayState = initialOverlayState;
  private status: ConnectionStatus = "connecting";
  private socket: SocketLike | null = null;
  private reconnectTimer: unknown = null;
  private attempt = 0;

  constructor(
    private readonly url: string,
    private readonly environment: ConnectionEnvironment,
    private readonly listener: ConnectionListener,
  ) {}

  start(): void {
    if (this.status === "stopped") this.status = "connecting";
    this.open();
  }

  /** Cleanup khi component unmount: đóng socket, huỷ timer, không reconnect nữa. */
  stop(): void {
    this.status = "stopped";
    if (this.reconnectTimer !== null) this.environment.clearTimer(this.reconnectTimer);
    this.reconnectTimer = null;
    const socket = this.socket;
    this.socket = null;
    socket?.close();
    this.notify();
  }

  private open(): void {
    const socket = this.environment.createSocket(this.url);
    this.socket = socket;
    socket.onopen = () => {
      this.attempt = 0;
      this.status = "connected";
      this.send(helloMessage(this.state));
      this.notify();
    };
    socket.onmessage = (event) => this.receive(event.data);
    socket.onerror = () => socket.close();
    socket.onclose = () => {
      if (this.socket !== socket) return;
      this.socket = null;
      this.scheduleReconnect();
    };
  }

  private scheduleReconnect(): void {
    if (this.status === "stopped") return;
    this.status = "reconnecting";
    this.notify();
    const delay = reconnectDelayMs(this.attempt, this.environment.random());
    this.attempt += 1;
    this.reconnectTimer = this.environment.setTimer(() => {
      this.reconnectTimer = null;
      if (this.status !== "stopped") this.open();
    }, delay);
  }

  private receive(data: unknown): void {
    if (typeof data !== "string") return;
    const parsed = parseStreamMessage(data);
    const transition = parsed.ok
      ? applyStreamMessage(this.state, parsed.value, this.environment.now())
      : rejectInvalidMessage(this.state);
    this.state = transition.state;
    if (transition.outgoing !== null) this.send(transition.outgoing);
    if (transition.newEffects.length > 0) this.listener.onEffects(transition.newEffects);
    if (parsed.ok && transition.voice !== null) this.listener.onVoice?.(transition.voice);
    this.notify();
  }

  private send(message: StateSyncClientMessage): void {
    if (!isValidClientMessage(message)) {
      throw new Error(`Overlay built an invalid state-sync message: ${message.message_type}`);
    }
    this.socket?.send(JSON.stringify(message));
  }

  private notify(): void {
    this.listener.onState(this.state, this.status);
  }
}
