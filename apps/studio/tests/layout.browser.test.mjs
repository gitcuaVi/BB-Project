/**
 * The mock pages of the other tests have no layout, so this one opens the real page in headless
 * Chromium: one frame per window size, screen and situation, served with the security policy of the
 * packaged app. Only the native host is replaced.
 */
import assert from "node:assert/strict";
import { execFile } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { extname, join } from "node:path";
import { before, describe, test } from "node:test";
import { promisify } from "node:util";
import { situations } from "./fixtures/host-replies.mjs";

const BROWSER_TIMEOUT_MS = 45_000;
/** Page time, not real time: every script has read the host and drawn by then. */
const SETTLED_AFTER_MS = 1_500;
/** Page time after which the browser gives the document back. */
const PAGE_LIFETIME_MS = 2_000;
const BROWSER_PATHS = [
  process.env.LQS_TEST_CHROMIUM,
  "C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe",
  "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe",
  "/usr/bin/google-chrome",
  "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
];
const browser = BROWSER_PATHS.find((path) => path !== undefined && existsSync(path));
/** A new profile starts these first and the page waits for them. */
const UNUSED_SERVICES = ["--no-first-run", "--disable-extensions", "--disable-component-update", "--disable-background-networking", "--disable-sync"];

const shell = new URL("../shell/", import.meta.url);
const { app } = JSON.parse(readFileSync(new URL("../src-tauri/tauri.conf.json", import.meta.url), "utf8"));
const [{ width, height, minWidth, minHeight }] = app.windows;
const CONTENT_TYPES = { ".html": "text/html; charset=utf-8", ".js": "text/javascript; charset=utf-8", ".css": "text/css; charset=utf-8" };
/** Seven keys and the button that opens the Overlay preview. */
const ROUND_BUTTONS = 8;
/** The longest sentence the round panel can answer with. */
const longestAnswer = ["round-control.js", "overlay-preview.js"]
  .flatMap((name) => [...readFileSync(new URL(name, shell), "utf8").matchAll(/"([^"\n]+\.)"/g)].map(([, sentence]) => sentence))
  .reduce((longest, sentence) => (sentence.length > longest.length ? sentence : longest));

/** The smallest and the first window, both sides of every breakpoint, and maximised on common monitors. */
const liveSizes = [[minWidth, minHeight], [minWidth, 620], [minWidth, 641], [740, 620], [863, 480], [864, 480], [width, 591], [width, 592], [width, height], [1366, 697], [1600, 420], [1920, 1009], [2560, 1009], [2560, 1369]];
const otherSizes = [[minWidth, minHeight], [740, 620], [width, height], [1920, 1009]];
const otherScreens = { packs: "pack-heading", connections: "youtube-heading", settings: "activation-heading" };
const frame = (situation, target, [frameWidth, frameHeight]) => ({ situation, target, width: frameWidth, height: frameHeight, name: `${situation}, ${target}, ${frameWidth}×${frameHeight}` });
const liveFrames = Object.keys(situations).flatMap((situation) => liveSizes.map((size) => frame(situation, "round-control-heading", size)));
const otherFrames = ["first run", "trouble"].flatMap((situation) => Object.values(otherScreens).flatMap((target) => otherSizes.map((size) => frame(situation, target, size))));
const frames = [...liveFrames, ...otherFrames];

/** Runs in the page before its own scripts. */
function installHost(replies) {
  const answers = replies[new URLSearchParams(location.search).get("situation")];
  window.problems = [];
  addEventListener("securitypolicyviolation", ({ violatedDirective, blockedURI }) => window.problems.push(`blocked: ${violatedDirective} ${blockedURI}`));
  addEventListener("error", ({ message, target }) => window.problems.push(`error: ${message ?? target.src ?? target.href}`), true);
  addEventListener("unhandledrejection", ({ reason }) => window.problems.push(`rejection: ${reason}`));
  window.__TAURI__ = { core: { invoke: async (command) => {
    if (!Object.hasOwn(answers, command)) throw new Error(`no reply for ${command}`);
    return structuredClone(answers[command]);
  } } };
}

/** What can be asked about a frame. This and the next three run in the page that holds the frames. */
function probe(view) {
  const page = view.document;
  const within = (box, outer) => box.left >= outer.left - 1 && box.right <= outer.right + 1 && box.top >= outer.top - 1 && box.bottom <= outer.bottom + 1;
  // Rounded corners take no clicks, so the probes stand a little inside.
  const isInFront = (element) => {
    const { left, right, top, bottom } = element.getBoundingClientRect();
    return top >= -1 && bottom <= view.innerHeight + 1 && [[left + 12, top + 8], [right - 12, top + 8], [left + 12, bottom - 8], [right - 12, bottom - 8]]
      .every(([x, y]) => element.contains(page.elementFromPoint(x, y)));
  };
  /** Whether every line of a text stays inside its holder. */
  const holds = (holder, element) => {
    const range = page.createRange();
    range.selectNodeContents(element);
    const box = holder.getBoundingClientRect();
    return [...range.getClientRects()].every((line) => within(line, box));
  };
  /** The browser cuts a placeholder that is too long without reporting any overflow. */
  const showsPlaceholder = (field) => {
    const { font, paddingLeft, paddingRight } = view.getComputedStyle(field);
    const pen = Object.assign(document.createElement("canvas").getContext("2d"), { font });
    return pen.measureText(field.placeholder).width <= field.clientWidth - parseFloat(paddingLeft) - parseFloat(paddingRight);
  };
  const buttons = [...page.querySelectorAll("#round-control button")];
  return { page, isInFront, holds, showsPlaceholder, buttons, hiddenButtons: () => buttons.filter((button) => !isInFront(button)).map((button) => button.textContent) };
}

/** Presses the shortcut of a locked key in a page scrolled to its end and shows the longest answer. */
async function refuseKey(view, { page, isInFront, holds, buttons, hiddenButtons }, longestAnswer) {
  const isElsewhere = page.getElementById("live-view").hidden;
  const places = () => buttons.map((button) => Math.round(button.getBoundingClientRect().top + view.scrollY));
  const placesBefore = places();
  view.scrollTo(0, page.documentElement.scrollHeight);
  const opened = isElsewhere && new Promise((resolve) => { view.addEventListener("hashchange", resolve, { once: true }); });
  const code = buttons.find((button) => button.disabled).getAttribute("aria-keyshortcuts").replace(/Control\+(?=\d)/, "Digit").replace("Control+", "Key");
  page.dispatchEvent(new view.KeyboardEvent("keydown", { code, ctrlKey: true }));
  const answer = page.getElementById("round-control-feedback");
  answer.textContent = longestAnswer;
  await opened;
  return {
    isAnswerInView: isInFront(answer) && holds(answer, answer),
    hiddenButtons: hiddenButtons(),
    haveButtonsMoved: !isElsewhere && places().some((place, index) => place !== placesBefore[index]),
  };
}

/** Opens the longest question the page can ask; Escape or a button closes it again. */
function askQuestion(view, { page, isInFront, holds }) {
  void view.askConfirmation({
    question: "Khôi phục cài đặt mặc định?",
    consequence: "Âm lượng và thời gian lưu giữ trở về mặc định. Khóa API, kích hoạt thiết bị và bộ câu hỏi đã chọn được giữ nguyên.",
    action: "Kết thúc phiên thử",
  });
  const dialog = page.getElementById("confirmation");
  const parts = [...dialog.querySelectorAll("h2, p, button")];
  const report = {
    hidden: parts.filter((part) => !isInFront(part) || !holds(dialog, part)).map((part) => part.textContent),
    focused: page.activeElement.id,
    isPageInert: page.elementFromPoint(4, 4)?.closest("dialog") !== null,
  };
  dialog.close();
  return report;
}

async function measureFrame({ contentWindow: view, dataset }, longestAnswer) {
  const probes = probe(view);
  const { page, isInFront, holds, showsPlaceholder, buttons, hiddenButtons } = probes;
  // Names and overview texts may end in an ellipsis, and text only for screen readers has no size;
  // everything else has to be readable in full.
  const texts = [...page.querySelectorAll("body *:not(script, option, .board__name, .overview span, .skip-link)")]
    .filter((element) => element.checkVisibility() && element.offsetWidth > 1
      && [...element.childNodes].some((node) => node.nodeType === Node.TEXT_NODE && node.data.trim() !== ""));
  const name = page.querySelector(".board__name");
  const bar = page.querySelector(".bar");
  const report = {
    name: dataset.name,
    problems: view.problems,
    overflow: Math.max(0, page.documentElement.scrollWidth - page.documentElement.clientWidth, bar.scrollWidth - bar.clientWidth, bar.scrollHeight - bar.clientHeight),
    roundButtons: buttons.length,
    hiddenButtons: hiddenButtons(),
    isTargetInFront: isInFront(page.getElementById(dataset.target)),
    cut: [
      ...texts.filter((element) => !holds(element.closest("button, .panel, .bar, main"), element)).map((element) => element.textContent),
      ...[...page.querySelectorAll("[placeholder]")].filter((field) => field.checkVisibility() && !showsPlaceholder(field)).map((field) => field.placeholder),
    ],
    isFirstNameWhole: name === null || name.scrollWidth <= name.clientWidth,
    unrenderedRegions: [...page.querySelectorAll("[role=status]")].filter((region) => region.closest("[hidden]") === null && !region.checkVisibility()).map(({ id }) => id),
  };
  // Going back through the page scrolls it upwards, to where the bar lies over it. A control that is
  // locked while its panel reads the host again takes no focus.
  const controls = [...page.querySelectorAll("main :enabled, main a")].filter((control) => control.checkVisibility()).reverse();
  const covered = controls.filter((control) => {
    control.focus();
    return page.activeElement === control && !isInFront(control);
  });
  return { ...report, covered: covered.map((control) => control.id || control.textContent), refusal: await refuseKey(view, probes, longestAnswer), confirmation: askQuestion(view, probes) };
}

/** Leaves the reports in the document. */
async function measureFrames(settledAfterMs, longestAnswer) {
  await new Promise((resolve) => { setTimeout(resolve, settledAfterMs); });
  const reports = await Promise.all([...document.querySelectorAll("iframe")].map(async (held) => {
    return measureFrame(held, longestAnswer);
  }));
  const output = document.createElement("pre");
  output.textContent = `REPORT${btoa(String.fromCharCode(...new TextEncoder().encode(JSON.stringify(reports))))}END`;
  document.body.append(output);
}

const holderPage = (held) => `<!doctype html><meta charset="utf-8"><title>frames</title><body>${held.map(({ name, situation, target, width: frameWidth, height: frameHeight }) => (
  `<iframe data-name="${name}" data-target="${target}" width="${frameWidth}" height="${frameHeight}" style="border:0;display:block" src="/shell/index.html?situation=${encodeURIComponent(situation)}#${target}"></iframe>`
)).join("")}<script>${[probe, refuseKey, askQuestion, measureFrame, measureFrames].join("\n")}
addEventListener("load", () => measureFrames(${SETTLED_AFTER_MS}, ${JSON.stringify(longestAnswer)}));</script>`;

function reply(pathname, held) {
  if (pathname === "/") return { type: ".html", body: holderPage(held) };
  if (pathname === "/host.js") return { type: ".js", body: `(${installHost})(${JSON.stringify(situations)});` };
  const file = new URL(pathname.replace("/shell/", "./"), shell);
  if (!pathname.startsWith("/shell/") || !file.href.startsWith(shell.href) || !existsSync(file)) return null;
  const body = readFileSync(file);
  return { type: extname(pathname), policy: app.security.csp, body: pathname.endsWith("/index.html")
    ? body.toString("utf8").replace("<head>", "<head><script src=\"/host.js\"></script>") : body };
}

async function measure(executable, held) {
  const server = createServer((request, response) => {
    const found = reply(new URL(request.url, "http://localhost").pathname, held);
    if (found === null) {
      response.writeHead(404).end();
      return;
    }
    response.writeHead(200, { "content-type": CONTENT_TYPES[found.type], "cache-control": "max-age=60", ...(found.policy && { "content-security-policy": found.policy }) }).end(found.body);
  });
  await new Promise((resolve) => { server.listen(0, "127.0.0.1", resolve); });
  const profile = mkdtempSync(join(tmpdir(), "lqs-studio-layout-"));
  try {
    const { stdout } = await promisify(execFile)(executable, ["--headless", "--disable-gpu", ...UNUSED_SERVICES, `--user-data-dir=${profile}`,
      "--window-size=2600,1400", `--virtual-time-budget=${PAGE_LIFETIME_MS}`, "--dump-dom", `http://127.0.0.1:${server.address().port}/`],
    { timeout: BROWSER_TIMEOUT_MS, maxBuffer: 16 * 1024 * 1024 });
    const encoded = /REPORT([A-Za-z0-9+/=]+)END/.exec(stdout)?.[1];
    if (encoded === undefined) throw new Error("browser did not report a layout");
    return JSON.parse(Buffer.from(encoded, "base64").toString("utf8"));
  } finally {
    server.close();
    rmSync(profile, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
  }
}

// CI must have a browser; a developer machine without Chromium skips these tests.
describe("Studio layout in a real browser", { skip: browser === undefined && process.env.CI === undefined }, () => {
  let reports = [];
  /** Every frame that breaks the rule, with what is wrong in it. */
  const failing = (among, find) => reports.filter(({ name }) => among.some((candidate) => candidate.name === name))
    .map((report) => [report.name, find(report)]).filter(([, found]) => found !== null);

  before(async () => {
    if (browser === undefined) throw new Error("set LQS_TEST_CHROMIUM to a Chromium executable");
    // One page lays out all its frames on one core, so two browsers share them.
    const halves = [0, 1].map((half) => frames.filter((_, index) => index % 2 === half));
    reports = (await Promise.all(halves.map((held) => measure(browser, held)))).flat();
  }, { timeout: BROWSER_TIMEOUT_MS + 5_000 });

  test("the page runs under the policy of the packaged app", () => {
    assert.equal(reports.length, frames.length);
    assert.deepEqual(failing(frames, ({ problems }) => (problems.length === 0 ? null : problems)), []);
  });

  test("every key of the round is in reach without scrolling, in any window and situation", () => {
    assert.deepEqual(failing(liveFrames, ({ roundButtons }) => (roundButtons === ROUND_BUTTONS ? null : roundButtons)), []);
    assert.deepEqual(failing(liveFrames, ({ hiddenButtons }) => (hiddenButtons.length === 0 ? null : hiddenButtons)), []);
  });

  test("the answer to a refused key comes into view from any screen and neither covers nor moves a key", () => {
    assert.deepEqual(failing(frames, ({ refusal }) => (refusal.isAnswerInView ? null : "answer not in view")), []);
    assert.deepEqual(failing(frames, ({ refusal }) => (refusal.hiddenButtons.length === 0 ? null : refusal.hiddenButtons)), []);
    assert.deepEqual(failing(liveFrames, ({ refusal }) => (refusal.haveButtonsMoved ? "keys moved" : null)), []);
  });

  test("a link opens its screen with the heading in view", () => {
    assert.deepEqual(failing(frames, ({ isTargetInFront }) => (isTargetInFront ? null : "heading hidden")), []);
  });

  test("the control that has the focus is never under the bar", () => {
    assert.deepEqual(failing(frames, ({ covered }) => (covered.length === 0 ? null : covered)), []);
  });

  test("the question before a destructive action fits any window and starts on the safe button", () => {
    const expected = JSON.stringify({ hidden: [], focused: "confirmation-keep", isPageInert: true });
    assert.deepEqual(failing(frames, ({ confirmation }) => (JSON.stringify(confirmation) === expected ? null : confirmation)), []);
  });

  test("nothing runs out of its panel, the bar or the window", () => {
    assert.deepEqual(failing(frames, ({ overflow }) => (overflow === 0 ? null : overflow)), []);
    assert.deepEqual(failing(frames, ({ cut }) => (cut.length === 0 ? null : cut)), []);
  });

  test("an ordinary full name fits in the leaderboard beside a five-digit score", () => {
    assert.deepEqual(failing(liveFrames, ({ isFirstNameWhole }) => (isFirstNameWhole ? null : "name cut")), []);
  });

  // Screen readers miss the first text of a region that was not rendered while it was empty.
  test("a live region with nothing to say yet is still rendered", () => {
    assert.deepEqual(failing(frames, ({ unrenderedRegions }) => (unrenderedRegions.length === 0 ? null : unrenderedRegions)), []);
  });
});
