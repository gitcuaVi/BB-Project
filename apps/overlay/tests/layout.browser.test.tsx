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
import type { CommentView, RoundResult } from "../src/contract/types.ts";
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

/** Baloo 2 chia hai tệp: Latin và tiếng Việt. Thiếu một tệp thì số đo là của font thay thế. */
const PACKAGED_FONT_FILES = 2;
/** Đệm dưới của bảng xếp hạng; nhiều hơn nghĩa là bảng chừa chỗ cho một hàng không hiện được. */
const LEADERBOARD_PADDING = 15;

const TWO_LINE_PROMPT = "Thành phố nào sau đây là thủ đô của nước Úc hiện nay?";
const FOUR_LINE_PROMPT = "Thành phố nào sau đây là thủ đô của nước Úc hiện nay, biết rằng nó nằm giữa Sydney và Melbourne và không giáp biển?";
const LONG_CHOICE = "Canberra, thuộc Lãnh thổ Thủ đô Úc nằm ở phía nam bang New South Wales";
const LONG_EXPLANATION = "Canberra được chọn làm thủ đô năm 1908 để dung hòa hai thành phố lớn nhất. ".repeat(4).trim();
/** Dài nhất contract cho phép: câu hỏi và giải thích 300 ký tự, nhãn 120 ký tự, gợi ý và đáp án 100 ký tự. */
const LONGEST_PROMPT = `${"Thành phố nào sau đây là thủ đô của nước Úc hiện nay, ".repeat(6).slice(0, 299)}?`;
const LONGEST_LABEL = `${LONG_CHOICE}, giữa hai thành phố lớn Sydney và Melbourne`.padEnd(120, "!").slice(0, 120);
const LONGEST_SAYING = "CÔNG CHA NHƯ NÚI THÁI SƠN NGHĨA MẸ NHƯ NƯỚC TRONG NGUỒN CHẢY RA MỘT LÒNG THỜ MẸ KÍNH CHA CHO TRÒN CHỮ".slice(0, 100);
const LONGEST_PATTERN = LONGEST_SAYING.replace(/\S/gu, "_");
const LONG_WORD = "CHRYSANTHEMUMS";
/** Gợi ý ba hàng ở cỡ ô lớn: dài thường gặp, chiếm nhiều chỗ nhất. */
const SAYING = "CÓ CÔNG MÀI SẮT CÓ NGÀY NÊN KIM";
/** Chữ rộng hơn văn bản thường: toàn chữ hoa, một từ không có chỗ ngắt, chữ Hán và emoji. */
const WIDE_TEXTS: Readonly<Record<string, string>> = {
  "capital letters": "THÀNH PHỐ NÀO SAU ĐÂY LÀ THỦ ĐÔ CỦA NƯỚC ÚC HIỆN NAY ",
  "one unbroken word": "W",
  "Chinese characters": "澳大利亚的首都是哪座城市",
  "emoji": "🎉🔥😂👏",
};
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

/** Chat đông, để vùng chat luôn có nhiều dòng hơn chỗ chứa. */
function withBusyChat(view: GameView): GameView {
  const participant = roundOf(viewOf("round-announcing")).result?.winner?.participant;
  if (participant === undefined) throw new Error("winner expected");
  const recentComments: readonly CommentView[] = Array.from({ length: 12 }, (_unused, index) => ({
    comment_id: `comment-${index}`,
    participant: { ...participant, platform_user_id: `chatter-${index}`, display_name: `Người xem số ${index}` },
    text: "một bình luận khá dài về câu hỏi đang chơi trong buổi live tối nay",
    text_visibility: "visible",
  }));
  return { ...view, recentComments };
}

const crowded = (fixtureName: string): GameView => withBusyChat(withFullLeaderboard(viewOf(fixtureName)));
const multipleChoice = crowded("multiple-choice-accepting");
const exactWord = crowded("round-accepting-answers");
const withImage = withQuestion(exactWord, { image_asset_id: "asset-1" });

const fullChoices = withQuestion(multipleChoice, {
  topic: "Địa lý",
  prompt: FOUR_LINE_PROMPT,
  choices: roundOf(multipleChoice).question.choices?.map((choice) => (choice.choice_key === "B" ? { ...choice, label: LONG_CHOICE } : choice)) ?? [],
});
const fullImage = withQuestion(withImage, { topic: "Địa lý", prompt: FOUR_LINE_PROMPT });
const longestChoices = withQuestion(multipleChoice, {
  topic: "Địa lý",
  prompt: LONGEST_PROMPT,
  choices: roundOf(multipleChoice).question.choices?.map((choice) => ({ ...choice, label: LONGEST_LABEL })) ?? [],
});
const longestImage = withQuestion(withImage, { topic: "Địa lý", prompt: LONGEST_PROMPT, display_pattern: LONGEST_PATTERN });
const longestHint = withQuestion(exactWord, { topic: "Ca dao", prompt: "Điền câu ca dao nói về công ơn cha mẹ", display_pattern: LONGEST_PATTERN });
const longestHintWithImage = withQuestion(longestHint, { image_asset_id: "asset-1" });
/** Ô chữ chỉ lật ra khi đáp án khớp gợi ý, nên kết quả phải mang đúng câu đã che. */
const longestResult: Partial<RoundResult> = { answer: LONGEST_SAYING, explanation: LONG_EXPLANATION };
const longestImageChoices = withQuestion(longestChoices, { image_asset_id: "asset-1" });

/** Đúng số ký tự contract đếm (theo code point), để emoji không bị cắt đôi. */
function fill(text: string, length: number): string {
  return Array.from(text.repeat(length)).slice(0, length).join("");
}

const wideScenarios = Object.fromEntries(Object.entries(WIDE_TEXTS).map(([name, text]) => [
  `longest prompt and choices in ${name}, accepting`,
  withQuestion(longestChoices, {
    prompt: fill(text, 300),
    choices: roundOf(longestChoices).question.choices?.map((choice) => ({ ...choice, label: fill(text, 120) })) ?? [],
  }),
]));
/** Hết giờ mà Overlay chưa nhận state mới, ví dụ khi đang mất kết nối. */
const EXPIRED = "answers closed, no new state yet";
const GIFTS = "two gifts at once";
const HINT = "longest hint, accepting";
const HINT_WITH_IMAGE = "longest hint with an image, accepting";
const WORD = "one long word, accepting";

const scenarios: Record<string, GameView> = {
  ...wideScenarios,
  [EXPIRED]: exactWord,
  "exact word, accepting": exactWord,
  "exact word, result": announced(exactWord),
  "exact word, result with a long explanation": announced(exactWord, { explanation: LONG_EXPLANATION }),
  "exact word, result without a winner": announced(exactWord, { winner: null }),
  "image, accepting": withImage,
  "image, result": announced(withImage),
  "choices, accepting": withQuestion(multipleChoice, { prompt: TWO_LINE_PROMPT }),
  "choices with an image, accepting": withQuestion(multipleChoice, { prompt: TWO_LINE_PROMPT, image_asset_id: "asset-1" }),
  "longest prompt and choices with a picture": longestImageChoices,
  "choices, result": announced(withQuestion(multipleChoice, { prompt: TWO_LINE_PROMPT }), { answer: "B" }),
  "choices, result with a long explanation": announced(withQuestion(multipleChoice, { prompt: TWO_LINE_PROMPT }), { answer: "B", explanation: LONG_EXPLANATION }),
  "topic, long prompt and choices, accepting": fullChoices,
  "topic, long prompt and choices, result with a long answer and explanation": announced(fullChoices, { answer: "B", explanation: LONG_EXPLANATION }),
  "topic, long prompt and image, accepting": fullImage,
  "topic, long prompt and image, result with a long explanation": announced(fullImage, { explanation: LONG_EXPLANATION }),
  "longest prompt and choices, accepting": longestChoices,
  "longest prompt and choices, result with the longest explanation": announced(longestChoices, { answer: "B", explanation: LONG_EXPLANATION }),
  "longest prompt and pattern with an image, accepting": longestImage,
  "longest prompt and pattern with an image, result with the longest explanation": announced(longestImage, longestResult),
  "saying, result": announced(withQuestion(exactWord, { display_pattern: SAYING.replace(/\S/gu, "_") }), { answer: SAYING }),
  "saying, result with a long explanation": announced(withQuestion(exactWord, { display_pattern: SAYING.replace(/\S/gu, "_") }), { answer: SAYING, explanation: LONG_EXPLANATION }),
  [HINT]: longestHint,
  "longest hint, result with the longest explanation": announced(longestHint, longestResult),
  [HINT_WITH_IMAGE]: longestHintWithImage,
  "longest hint with an image, result with the longest explanation": announced(longestHintWithImage, longestResult),
  [WORD]: withQuestion(exactWord, { display_pattern: "_".repeat(LONG_WORD.length) }),
  "longest hint without a space, accepting": withQuestion(longestHint, { display_pattern: "_".repeat(100) }),
  [GIFTS]: exactWord,
  "preparing": crowded("round-preparing"),
  "countdown": crowded("round-countdown"),
  "between questions": crowded("session-idle"),
  "paused": crowded("session-paused"),
  "finished": crowded("session-completed"),
};

/** Người tặng quà cần đọc được tên mình và món quà, kể cả khi hai quà tới sát nhau. */
const giftEffects: readonly ActiveEffect[] = [["Nguyễn Thị Ánh Tuyết", "Hoa hồng", 5], ["Đặng Quốc Việt", "Sư tử", 1]].map(([name, gift, count], index) => ({
  effect: {
    effect_id: `gift-${index}`,
    effect_type: "gift_received",
    participant: { platform: "simulator", platform_user_id: `giver-${index}`, display_name: String(name) },
    gift: { gift_name: String(gift), gift_count: Number(count) },
  },
  startedAtMs: 0,
  endsAtMs: 3_000,
}) as ActiveEffect);
/** Hết giờ và người thắng thường hiện cùng lúc, nên phải nằm chung một hàng dưới bảng xếp hạng. */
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
async function measureStages(): Promise<void> {
  await document.fonts.ready;
  const required = ".header__round, .question__number, .question__prompt, .question__image, .pattern__cell, .choices__item, .clock, .result, .result > *, .notice, .finale";
  // Sau khi công bố, câu hỏi và nhãn được rút gọn; thẻ kết quả nhắc lại đủ đáp án.
  const readable = ".question:not(.question--answered) :is(.question__prompt, .choices__label), .result__answer, .result__explanation, .clock__caption > *, .notice p, .finale p, .effect--gift_received > *";
  const isTextWhole = (element: Element) => {
    const box = element.getBoundingClientRect();
    const range = document.createRange();
    range.selectNodeContents(element);
    return Array.from(range.getClientRects()).every((line) => {
      const middle = (line.top + line.bottom) / 2;
      return middle > box.top && middle < box.bottom && line.left >= box.left - 1 && line.right <= box.right + 1;
    });
  };
  // Dấu tiếng Việt cao và thấp nhất. Nội dung là chữ tự do, nên phải đủ chỗ cho chúng dù mẫu không có.
  const tallestText = "ỄẪỖ Ặg";
  const canvas = document.createElement("canvas").getContext("2d");
  if (canvas === null) throw new Error("canvas expected");
  /** Số px nét chữ vượt khung cắt của chính phần tử, ở dòng đầu và dòng cuối còn thấy. */
  const cutInk = (element: Element): number => {
    const style = getComputedStyle(element);
    if (style.overflowY === "visible" || !Array.from(element.childNodes).some((node) => node.nodeType === Node.TEXT_NODE)) return 0;
    canvas.font = `${style.fontWeight} ${style.fontSize} ${style.fontFamily}`;
    const ink = canvas.measureText(tallestText);
    const box = element.getBoundingClientRect();
    const range = document.createRange();
    range.selectNodeContents(element);
    const lines = Array.from(range.getClientRects()).filter((line) => (line.top + line.bottom) / 2 > box.top && (line.top + line.bottom) / 2 < box.bottom);
    return Math.max(0, ...lines.map((line) => {
      const baseline = line.top + ink.fontBoundingBoxAscent;
      return Math.max(box.top - (baseline - ink.actualBoundingBoxAscent), baseline + ink.actualBoundingBoxDescent - box.bottom);
    }));
  };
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
    const fullRows = rows.filter((row) => board !== undefined && isInside(row, board));
    const covered = Array.from(stage.querySelectorAll(".question, .notice, .finale, .clock, .result, .leaderboard, .disclosure")).filter((element) => (
      effects.some((effect) => overlaps(element, effect.getBoundingClientRect()))
    ));
    const panelBottom = stage.querySelector(".leaderboard")?.getBoundingClientRect().bottom ?? 0;
    const chat = stage.querySelector(".chat")?.getBoundingClientRect();
    const hint = stage.querySelector(".clock__hint");
    const tileRows = new Map<number, DOMRect[]>();
    for (const box of Array.from(stage.querySelectorAll(".pattern__cell"), (tile) => tile.getBoundingClientRect())) {
      tileRows.set(Math.round(box.top), [...(tileRows.get(Math.round(box.top)) ?? []), box]);
    }
    return {
      tileRowWidths: Array.from(tileRows.values(), (row) => Math.round((row.at(-1)?.right ?? 0) - (row[0]?.left ?? 0))),
      isHintVisible: hint !== null && getComputedStyle(hint).visibility === "visible",
      loadedFonts: Array.from(document.fonts).filter((face) => face.status === "loaded").length,
      truncated: Array.from(stage.querySelectorAll(readable)).filter((element) => !isTextWhole(element)).map((element) => element.className),
      imageHeight: Math.round(stage.querySelector(".question__image")?.getBoundingClientRect().height ?? 0),
      cutChatLines: Array.from(stage.querySelectorAll(".chat__line")).filter((line) => chat !== undefined && overlaps(line, chat) && !isInside(line, chat)).length,
      effectsInside: effects.filter((effect) => isInside(effect, overlay)).length,
      covered: covered.map((element) => element.className),
      name: stage.dataset["scenario"],
      cutAccents: Array.from(stage.querySelectorAll("*")).filter((element) => cutInk(element) > 1).map((element) => `${element.className} ${cutInk(element).toFixed(1)}px`),
      clipped: clipped.map((element) => element.className),
      fullRows: fullRows.length,
      emptyBand: Math.round(panelBottom - (fullRows.at(-1)?.getBoundingClientRect().bottom ?? 0)),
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
  /** Dòng chữ mà dấu tiếng Việt bị khung cắt mất. */
  readonly cutAccents: readonly string[];
  readonly loadedFonts: number;
  /** Chữ người xem cần đọc nhưng bị rút gọn hoặc tràn. */
  readonly truncated: readonly string[];
  readonly imageHeight: number;
  readonly isHintVisible: boolean;
  /** Bề rộng từng hàng ô chữ, từ trên xuống. */
  readonly tileRowWidths: readonly number[];
  readonly cutChatLines: number;
  readonly fullRows: number;
  /** Khoảng trống dưới hàng cuối cùng còn thấy của bảng xếp hạng. */
  readonly emptyBand: number;
  readonly cutRows: number;
  /** Số effect nằm trọn trong vùng an toàn. */
  readonly effectsInside: number;
  /** Nội dung bị effect che. */
  readonly covered: readonly string[];
}

/** Đúng các tệp CSS và font Overlay nạp; font nhúng thẳng vào trang vì trang mở từ `file:`. */
function overlayStyles(): string {
  const read = (path: string) => readFileSync(new URL(path, import.meta.url));
  const imports = read("../src/main.tsx").toString("utf8").matchAll(/import "\.(\/styles\/\w+\.css)"/g);
  return Array.from(imports, ([, path]) => read(`../src${path}`).toString("utf8"))
    .join("\n")
    .replace(/url\("(\/fonts\/[\w-]+\.woff2)"\)/g, (_match, path: string) => `url("data:font/woff2;base64,${read(`../public${path}`).toString("base64")}")`);
}

function pageHtml(): string {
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
      <OverlayRoot view={{ ...view, voice: { ...view.voice, is_ai_voice_enabled: true } }} connection="connected" effects={name === GIFTS ? giftEffects : activeEffects} frameClock={{ now: () => (name === EXPIRED ? 3_600_000 : 0), requestFrame: () => 0, cancelFrame: () => {} }} />
    </div>,
  ).replaceAll("../assets/asset-1", WIDE_IMAGE));
  return `<!doctype html><html lang="vi"><head><meta charset="utf-8"><style>${overlayStyles()}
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
      ["--headless", "--disable-gpu", "--no-first-run", `--user-data-dir=${join(directory, "profile")}`, "--window-size=1080,1920", "--virtual-time-budget=2000", "--dump-dom", pathToFileURL(page).href],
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
    expect(report?.loadedFonts).toBe(PACKAGED_FONT_FILES);
    expect(report?.clipped).toEqual([]);
    expect(report?.truncated).toEqual([]);
    expect(report?.cutAccents).toEqual([]);
    expect(report?.fullRows).toBeGreaterThanOrEqual(1);
    expect(report?.cutRows).toBe(0);
    expect(report?.emptyBand).toBeLessThanOrEqual(LEADERBOARD_PADDING);
    expect(report?.cutChatLines).toBe(0);
  });

  it.each(Object.keys(scenarios).filter((name) => name.includes("image") && name.endsWith("accepting")))("keeps the picture recognisable: %s", (name) => {
    expect(reports.find((candidate) => candidate.name === name)?.imageHeight).toBeGreaterThanOrEqual(240);
  });

  // Hai nhãn cảm ơn không vừa một hàng, nên nhãn cũ được phép che bảng xếp hạng trong chốc lát.
  it.each(Object.keys(scenarios).filter((name) => name !== GIFTS))("keeps effects clear of the question, result and scores: %s", (name) => {
    const report = reports.find((candidate) => candidate.name === name);
    expect(report?.effectsInside).toBe(activeEffects.length);
    expect(report?.covered).toEqual([]);
  });

  it("stops telling viewers to answer once the time is over", () => {
    expect(reports.find((report) => report.name === "exact word, accepting")?.isHintVisible).toBe(true);
    expect(reports.find((report) => report.name === EXPIRED)?.isHintVisible).toBe(false);
  });

  it("keeps a long word in one piece", () => {
    expect(reports.find((report) => report.name === WORD)?.tileRowWidths).toHaveLength(1);
  });

  it.each([HINT, HINT_WITH_IMAGE])("shares the letter tiles evenly between the rows: %s", (name) => {
    const widths = reports.find((report) => report.name === name)?.tileRowWidths ?? [];
    expect(widths.length).toBeGreaterThan(1);
    expect(Math.min(...widths) / Math.max(...widths)).toBeGreaterThanOrEqual(0.7);
  });

  it("keeps the whole leaderboard next to a short question and its result", () => {
    expect(reports.find((report) => report.name === "exact word, result")?.fullRows).toBe(5);
  });
});
