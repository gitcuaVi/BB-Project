// @vitest-environment node
/// <reference types="node" />
/**
 * jsdom không tính layout, nên bố cục được đo trong Chromium headless: render tĩnh các trạng thái
 * dày nội dung nhất rồi kiểm phần bắt buộc có nằm trọn trong vùng của nó hay bị cắt.
 */
import { execFile } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { promisify } from "node:util";
import { renderToStaticMarkup } from "react-dom/server";
import { beforeAll, describe, expect, it } from "vitest";
import type { RoundResult } from "../src/contract/types.ts";
import { parseStreamMessage } from "../src/contract/validate.ts";
import { OverlayRoot } from "../src/components/OverlayRoot.tsx";
import { SAFE_AREA_PRESETS, STAGE_HEIGHT, STAGE_WIDTH } from "../src/layout/stage.ts";
import type { ActiveEffect } from "../src/effects/effectScheduler.ts";
import { type GameView, applyStreamMessage, initialOverlayState } from "../src/sync/overlayState.ts";
import { validSnapshot } from "./fixtures.ts";

const BROWSER_TIMEOUT_MS = 30_000;
const BROWSER_PATHS = [
  process.env["LQS_TEST_CHROMIUM"],
  "C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe",
  "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe",
  "/usr/bin/google-chrome",
  "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
];
const browser = BROWSER_PATHS.find((path) => path !== undefined && existsSync(path));

const TWO_LINE_PROMPT = "Thành phố nào sau đây là thủ đô của nước Úc hiện nay?";
const FOUR_LINE_PROMPT = "Thành phố nào sau đây là thủ đô của nước Úc hiện nay, biết rằng nó nằm giữa Sydney và Melbourne và không giáp biển?";
const LONG_CHOICE = "Canberra, thuộc Lãnh thổ Thủ đô Úc nằm ở phía nam bang New South Wales";
const LONG_EXPLANATION = "Canberra được chọn làm thủ đô năm 1908 để dung hòa hai thành phố lớn nhất. ".repeat(4).trim();
const WIDE_IMAGE = "data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='1600' height='900'/%3E";

function viewOf(fixtureName: string): GameView {
  const parsed = parseStreamMessage(JSON.stringify(validSnapshot(fixtureName)));
  if (!parsed.ok) throw new Error(parsed.reason);
  const view = applyStreamMessage(initialOverlayState, parsed.value, 0).state.view;
  if (view === null) throw new Error("view expected");
  return view;
}

function roundOf(view: GameView): NonNullable<GameView["round"]> {
  if (view.round === null) throw new Error("round expected");
  return view.round;
}

/** Bảng xếp hạng đầy, vì đó là lúc bố cục chật nhất. */
function withFullLeaderboard(view: GameView): GameView {
  const participant = roundOf(viewOf("round-announcing")).result?.winner?.participant;
  if (participant === undefined) throw new Error("winner expected");
  const entries = [1, 2, 3, 4, 5].map((rank) => ({
    rank,
    participant: { ...participant, platform_user_id: `viewer-${rank}`, display_name: `Người chơi số ${rank}` },
    total_score: 1000 - rank * 100,
    correct_answers_count: 6 - rank,
    total_correct_response_time_ms: rank * 1000,
  }));
  return { ...view, leaderboard: { ...view.leaderboard, entries } };
}

function withQuestion(view: GameView, change: Partial<NonNullable<GameView["round"]>["question"]>): GameView {
  const round = roundOf(view);
  return { ...view, round: { ...round, question: { ...round.question, ...change } } };
}

function announced(view: GameView, change: Partial<RoundResult> = {}): GameView {
  const announcing = roundOf(viewOf("round-announcing"));
  if (announcing.result === undefined) throw new Error("result expected");
  return { ...view, round: { ...announcing, question: roundOf(view).question, result: { ...announcing.result, ...change } } };
}

const multipleChoice = withFullLeaderboard(viewOf("multiple-choice-accepting"));
const exactWord = withFullLeaderboard(viewOf("round-accepting-answers"));
const withImage = withQuestion(exactWord, { image_asset_id: "asset-1" });

const fullChoices = withQuestion(multipleChoice, {
  topic: "Địa lý",
  prompt: FOUR_LINE_PROMPT,
  choices: roundOf(multipleChoice).question.choices?.map((choice) => (choice.choice_key === "B" ? { ...choice, label: LONG_CHOICE } : choice)) ?? [],
});
const fullImage = withQuestion(withImage, { topic: "Địa lý", prompt: FOUR_LINE_PROMPT });

const scenarios: Record<string, GameView> = {
  "exact word, accepting": exactWord,
  "exact word, result": announced(exactWord),
  "exact word, result with a long explanation": announced(exactWord, { explanation: LONG_EXPLANATION }),
  "exact word, result without a winner": announced(exactWord, { winner: null }),
  "image, accepting": withImage,
  "image, result": announced(withImage),
  "choices, accepting": withQuestion(multipleChoice, { prompt: TWO_LINE_PROMPT }),
  "choices, result": announced(withQuestion(multipleChoice, { prompt: TWO_LINE_PROMPT }), { answer: "B" }),
  "choices, result with a long explanation": announced(withQuestion(multipleChoice, { prompt: TWO_LINE_PROMPT }), { answer: "B", explanation: LONG_EXPLANATION }),
  "topic, long prompt and choices, accepting": fullChoices,
  "topic, long prompt and choices, result with a long answer and explanation": announced(fullChoices, { answer: "B", explanation: LONG_EXPLANATION }),
  "topic, long prompt and image, accepting": fullImage,
  "topic, long prompt and image, result with a long explanation": announced(fullImage, { explanation: LONG_EXPLANATION }),
};

/** Hết giờ và người thắng thường hiện cùng lúc; người thắng là effect mới nhất, nằm dưới cùng. */
const activeEffects: readonly ActiveEffect[] = [
  { effect: { effect_id: "time-up", effect_type: "time_up" }, startedAtMs: 0, endsAtMs: 1_500 },
  {
    effect: {
      effect_id: "winner",
      effect_type: "winner_revealed",
      participant: { platform: "simulator", platform_user_id: "viewer-1", display_name: "Người xem có tên hiển thị rất dài ".repeat(3).trim() },
    },
    startedAtMs: 0,
    endsAtMs: 3_000,
  },
];

/** Chạy trong trang: liệt kê phần bắt buộc bị cắt và số hàng xếp hạng nhìn thấy trọn vẹn. */
function measureStages(): void {
  const required = ".header__round, .question__prompt, .question__image, .pattern__cell, .choices__item, .timer, .result, .result > *";
  const report = Array.from(document.querySelectorAll<HTMLElement>(".stage"), (stage) => {
    const isInside = (element: Element, box: DOMRect) => {
      const rect = element.getBoundingClientRect();
      return rect.height > 0 && rect.top >= box.top - 1 && rect.bottom <= box.bottom + 1 && rect.left >= box.left - 1 && rect.right <= box.right + 1;
    };
    const overlay = stage.querySelector(".overlay")?.getBoundingClientRect();
    if (overlay === undefined) throw new Error("overlay expected");
    const clipped = Array.from(stage.querySelectorAll(required)).filter((element) => {
      const region = element.closest(".region")?.getBoundingClientRect();
      return region === undefined || !isInside(element, region) || !isInside(element, overlay);
    });
    const board = stage.querySelector(".region--leaderboard")?.getBoundingClientRect();
    const rows = Array.from(stage.querySelectorAll(".leaderboard__row"));
    const overlaps = (element: Element, box: DOMRect) => {
      const rect = element.getBoundingClientRect();
      return rect.top < box.bottom - 1 && rect.bottom > box.top + 1 && rect.left < box.right - 1 && rect.right > box.left + 1;
    };
    const effects = Array.from(stage.querySelectorAll(".effect"));
    const newestEffect = effects.at(-1)?.getBoundingClientRect();
    const covered = Array.from(stage.querySelectorAll(".question, .timer, .result, .disclosure")).filter((element) => (
      effects.some((effect) => overlaps(element, effect.getBoundingClientRect()))
    ));
    const coveredRows = rows.filter((row) => board !== undefined && isInside(row, board) && newestEffect !== undefined && overlaps(row, newestEffect));
    return {
      effectsInside: effects.filter((effect) => isInside(effect, overlay)).length,
      covered: [...covered, ...coveredRows].map((element) => element.className),
      name: stage.dataset["scenario"],
      clipped: clipped.map((element) => element.className),
      fullRows: board === undefined ? 0 : rows.filter((row) => isInside(row, board)).length,
      cutRows: board === undefined ? 0 : rows.filter((row) => overlaps(row, board) && !isInside(row, board)).length,
    };
  });
  const output = document.createElement("pre");
  output.id = "report";
  output.textContent = `REPORT${btoa(JSON.stringify(report))}END`;
  document.body.append(output);
}

interface StageReport {
  readonly name: string;
  readonly clipped: readonly string[];
  readonly fullRows: number;
  readonly cutRows: number;
  /** Số effect nằm trọn trong vùng an toàn. */
  readonly effectsInside: number;
  /** Nội dung bị effect che. */
  readonly covered: readonly string[];
}

function pageHtml(): string {
  const styles = ["theme", "overlay"].map((name) => readFileSync(new URL(`../src/styles/${name}.css`, import.meta.url), "utf8")).join("\n");
  const { top, bottom, side } = SAFE_AREA_PRESETS.tiktok;
  const stages = Object.entries(scenarios).map(([name, view]) => renderToStaticMarkup(
    <div
      className="stage"
      data-scenario={name}
      style={{
        width: STAGE_WIDTH,
        height: STAGE_HEIGHT,
        ["--safe-top" as string]: `${top}px`,
        ["--safe-bottom" as string]: `${bottom}px`,
        ["--safe-side" as string]: `${side}px`,
      }}
    >
      <OverlayRoot view={{ ...view, voice: { ...view.voice, is_ai_voice_enabled: true } }} connection="connected" effects={activeEffects} frameClock={{ now: () => 0, requestFrame: () => 0, cancelFrame: () => {} }} />
    </div>,
  ).replaceAll("../assets/asset-1", WIDE_IMAGE));
  return `<!doctype html><html lang="vi"><head><meta charset="utf-8"><style>${styles}
    * { animation: none !important; }</style></head><body>${stages.join("")}
    <script>window.addEventListener("load", ${measureStages.toString()});</script></body></html>`;
}

async function measure(executable: string): Promise<readonly StageReport[]> {
  const directory = mkdtempSync(join(tmpdir(), "lqs-overlay-layout-"));
  try {
    const page = join(directory, "layout.html");
    writeFileSync(page, pageHtml());
    const { stdout } = await promisify(execFile)(
      executable,
      ["--headless", "--disable-gpu", "--no-first-run", `--user-data-dir=${join(directory, "profile")}`, "--window-size=1080,1920", "--dump-dom", pathToFileURL(page).href],
      { timeout: BROWSER_TIMEOUT_MS, maxBuffer: 16 * 1024 * 1024 },
    );
    const encoded = /REPORT([A-Za-z0-9+/=]+)END/.exec(stdout)?.[1];
    if (encoded === undefined) throw new Error("browser did not report a layout");
    return JSON.parse(Buffer.from(encoded, "base64").toString("utf8")) as StageReport[];
  } finally {
    rmSync(directory, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
  }
}

// CI phải có trình duyệt; máy phát triển không có Chromium thì bỏ qua.
describe.skipIf(browser === undefined && process.env["CI"] === undefined)("overlay layout in a real browser", () => {
  let reports: readonly StageReport[] = [];

  beforeAll(async () => {
    if (browser === undefined) throw new Error("set LQS_TEST_CHROMIUM to a Chromium executable");
    reports = await measure(browser);
  }, BROWSER_TIMEOUT_MS + 5_000);

  it.each(Object.keys(scenarios))("shows everything viewers need: %s", (name) => {
    const report = reports.find((candidate) => candidate.name === name);
    expect(report?.clipped).toEqual([]);
    expect(report?.fullRows).toBeGreaterThanOrEqual(1);
    expect(report?.cutRows).toBe(0);
  });

  it.each(Object.keys(scenarios))("keeps effects clear of the question, result and scores: %s", (name) => {
    const report = reports.find((candidate) => candidate.name === name);
    expect(report?.effectsInside).toBe(activeEffects.length);
    expect(report?.covered).toEqual([]);
  });

  it("keeps the whole leaderboard next to a short question and its result", () => {
    expect(reports.find((report) => report.name === "exact word, result")?.fullRows).toBe(5);
  });
});
