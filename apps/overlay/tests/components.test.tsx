import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import type { GameSnapshot } from "../src/contract/types.ts";
import { parseStreamMessage } from "../src/contract/validate.ts";
import { OverlayRoot } from "../src/components/OverlayRoot.tsx";
import { patternCells } from "../src/components/DisplayPattern.tsx";
import type { FrameClock } from "../src/components/TimerBar.tsx";
import { SAFE_AREA_PRESETS, STAGE_HEIGHT, STAGE_WIDTH, resolveSafeArea, stageScale } from "../src/layout/stage.ts";
import { type GameView, applyStreamMessage, initialOverlayState } from "../src/sync/overlayState.ts";
import { snapshotFixtures, validSnapshot } from "./fixtures.ts";

afterEach(cleanup);

/** Frame clock điều khiển tay: test tự chọn thời điểm vẽ. */
function manualFrameClock(start: number) {
  let now = start;
  const callbacks: (() => void)[] = [];
  const clock: FrameClock = {
    now: () => now,
    requestFrame: (callback) => callbacks.push(callback),
    cancelFrame: () => {},
  };
  return {
    clock,
    advanceTo(next: number) {
      now = next;
      act(() => callbacks.splice(0).forEach((callback) => callback()));
    },
  };
}

function viewOf(fixtureName: string, localReceivedAtMs = 0): GameView {
  const parsed = parseStreamMessage(JSON.stringify(validSnapshot(fixtureName)));
  if (!parsed.ok) throw new Error(parsed.reason);
  const view = applyStreamMessage(initialOverlayState, parsed.value, localReceivedAtMs).state.view;
  if (view === null) throw new Error("view expected");
  return view;
}

function withRound(view: GameView, change: (round: NonNullable<GameView["round"]>) => NonNullable<GameView["round"]>): GameView {
  if (view.round === null) throw new Error("round expected");
  return { ...view, round: change(view.round) };
}

describe("overlay rendering", () => {
  it.each(snapshotFixtures.filter(([name]) => name.startsWith("valid/")))("renders snapshot %s without errors", (_name, fixture) => {
    const parsed = parseStreamMessage(JSON.stringify(fixture.message));
    if (!parsed.ok) throw new Error(parsed.reason);
    const view = applyStreamMessage(initialOverlayState, parsed.value, 0).state.view;
    const { container } = render(<OverlayRoot view={view} connection="connected" frameClock={manualFrameClock(0).clock} />);
    expect(container.querySelector(".overlay")).not.toBeNull();
  });

  it("shows question, pattern and choices while accepting answers", () => {
    const { container } = render(<OverlayRoot view={viewOf("multiple-choice-accepting")} connection="connected" frameClock={manualFrameClock(0).clock} />);
    expect(screen.getByRole("heading", { name: "Thủ đô của Úc?" })).toBeTruthy();
    expect(Array.from(container.querySelectorAll(".choices__item"), (item) => item.textContent)).toEqual(["ASydney", "BCanberra", "CMelbourne", "DPerth"]);
  });

  it("hides the prompt while preparing", () => {
    render(<OverlayRoot view={viewOf("round-preparing")} connection="connected" />);
    expect(screen.getByText("Đang chuẩn bị câu hỏi…")).toBeTruthy();
    expect(screen.queryByRole("heading")).toBeNull();
  });

  it("never shows the answer before the result is announced", () => {
    const accepting = viewOf("round-accepting-answers");
    const { container } = render(<OverlayRoot view={accepting} connection="connected" frameClock={manualFrameClock(0).clock} />);
    expect(container.querySelector(".result")).toBeNull();
    cleanup();
    render(<OverlayRoot view={viewOf("round-announcing")} connection="connected" />);
    expect(screen.getByText("Đáp án")).toBeTruthy();
  });

  it("renders the result with winner and counts", () => {
    const view = viewOf("round-announcing");
    const { container } = render(<OverlayRoot view={view} connection="connected" />);
    const result = view.round?.result;
    if (result?.winner == null) throw new Error("fixture must have a winner");
    expect(screen.getByText(result.answer)).toBeTruthy();
    expect(container.querySelector(".result__winner-name")?.textContent).toBe(result.winner.participant.display_name);
    expect(screen.getByText(`${result.correct_users_count} / ${result.unique_participants_count} người trả lời đúng`)).toBeTruthy();
  });

  it("announces the label of the correct choice, not only its letter", () => {
    const question = viewOf("multiple-choice-accepting").round?.question;
    if (question === undefined) throw new Error("question expected");
    const view = withRound(viewOf("round-announcing"), (round) => {
      if (round.result === undefined) throw new Error("result expected");
      return { ...round, question, result: { ...round.result, answer: "B" } };
    });
    const { container } = render(<OverlayRoot view={view} connection="connected" />);
    expect(container.querySelector(".result__answer")?.textContent).toBe("B · Canberra");
  });

  it("keeps the result visible when showing_result returns to announcing for replay", () => {
    const announced = viewOf("round-announcing");
    const finished = withRound(announced, (round) => ({ ...round, round_state: "showing_result" }));
    const { container, rerender } = render(<OverlayRoot view={finished} connection="connected" />);
    const originalResult = container.querySelector(".result")?.textContent;
    const replay = { ...announced, voice: { ...announced.voice, current_job: { voice_job_id: "replay-1", round_id: announced.round?.round_id ?? "round-1", status: "playing" as const } } };
    rerender(<OverlayRoot view={replay} connection="connected" />);
    expect(container.querySelector(".result")?.textContent).toBe(originalResult);
    expect(screen.queryByRole("timer")).toBeNull();
  });

  it("renders platform text containing HTML as plain text", () => {
    const view = viewOf("round-announcing");
    const hostile = withRound(view, (round) => {
      if (round.result === undefined) throw new Error("result expected");
      const winner = round.result.winner;
      if (winner === null) throw new Error("winner expected");
      return { ...round, result: { ...round.result, winner: { ...winner, participant: { ...winner.participant, display_name: "<img src=x onerror=alert(1)>Kyn" } } } };
    });
    const { container } = render(<OverlayRoot view={hostile} connection="connected" />);
    expect(container.querySelector("img[src=x], [onerror]")).toBeNull();
    expect(container.querySelector(".result__winner-name")?.textContent).toBe("<img src=x onerror=alert(1)>Kyn");
  });

  it("shows the AI voice disclosure when enabled", () => {
    render(<OverlayRoot view={viewOf("multiple-choice-accepting")} connection="connected" frameClock={manualFrameClock(0).clock} />);
    expect(screen.getByText("Giọng đọc do AI tạo")).toBeTruthy();
  });

  it("shows a reconnect banner but keeps the last state", () => {
    render(<OverlayRoot view={viewOf("multiple-choice-accepting")} connection="reconnecting" frameClock={manualFrameClock(0).clock} />);
    expect(screen.getByRole("status").textContent).toContain("đang kết nối lại");
    expect(screen.getByRole("heading", { name: "Thủ đô của Úc?" })).toBeTruthy();
  });

  it("counts the timer down from the engine deadline", () => {
    const view = viewOf("multiple-choice-accepting", 100);
    const timer = view.round?.timer;
    if (timer == null) throw new Error("timer expected");
    const frames = manualFrameClock(100);
    render(<OverlayRoot view={view} connection="connected" frameClock={frames.clock} />);
    const expectedAtStart = Math.ceil((timer.ends_at_monotonic_ms - view.clock.serverMonotonicMs) / 1000);
    expect(screen.getByRole("timer").textContent).toBe(String(expectedAtStart));
    frames.advanceTo(100 + 60_000);
    expect(screen.getByRole("timer").textContent).toBe("0");
  });
});

describe("layout helpers", () => {
  it("scales the 9:16 stage to 1080×1920 and 720×1280 exactly", () => {
    expect(stageScale(STAGE_WIDTH, STAGE_HEIGHT)).toBe(1);
    expect(stageScale(720, 1280)).toBeCloseTo(2 / 3);
    expect(stageScale(1920, 1080)).toBeCloseTo(1080 / 1920);
  });

  it("keeps the single-platform safe area presets", () => {
    expect(resolveSafeArea(null)).toEqual(SAFE_AREA_PRESETS.tiktok);
    expect(resolveSafeArea("youtube")).toEqual(SAFE_AREA_PRESETS.youtube);
    expect(resolveSafeArea("none")).toEqual(SAFE_AREA_PRESETS.none);
  });

  it("takes the largest edge of every platform that is live at once", () => {
    expect(resolveSafeArea("youtube,tiktok")).toEqual({ top: 240, bottom: 420, side: 48 });
    expect(resolveSafeArea(" youtube , none ")).toEqual(SAFE_AREA_PRESETS.youtube);
    expect(resolveSafeArea("youtube,youtube")).toEqual(SAFE_AREA_PRESETS.youtube);
  });

  it("falls back to the default preset instead of shrinking on a typo", () => {
    for (const bad of ["", "youtub", "youtube,", "youtube,facebook", "__proto__", "constructor"]) {
      expect(resolveSafeArea(bad), bad).toEqual(SAFE_AREA_PRESETS.tiktok);
    }
  });

  it("splits display patterns into grapheme cells", () => {
    expect(patternCells("L_G____")).toHaveLength(7);
    expect(patternCells("bật")).toEqual(["b", "ậ", "t"]);
  });

  it("only renders snapshots that passed validation", () => {
    const snapshot = validSnapshot("round-accepting-answers") as GameSnapshot;
    expect(parseStreamMessage(JSON.stringify({ ...snapshot, round: { ...snapshot.round, answer: "LIGHTER" } })).ok).toBe(false);
  });
});
