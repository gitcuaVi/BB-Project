import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

const script = readFileSync(new URL("../shell/overview.js", import.meta.url));
let sequence = 0;

/** One status line per entry: `{ text, tone, isPanelHidden, isViewHidden, empty, only }`. */
async function openWindow(lines) {
  const observers = [];
  globalThis.MutationObserver = class {
    constructor(callback) { this.callback = callback; this.watched = []; observers.push(this); }
    observe(node) { this.watched.push(node); }
  };
  const announcement = { textContent: "" };
  const statuses = Object.entries(lines).map(([id, line]) => {
    const panel = { hidden: line.isPanelHidden ?? false };
    const view = { hidden: line.isViewHidden ?? true };
    return [id, { textContent: line.text ?? "", dataset: { tone: line.tone ?? "idle" }, panel, view, closest: (selector) => (selector === ".view" ? view : panel) }];
  });
  const sources = Object.fromEntries(statuses);
  const items = Object.entries(lines).map(([id, line]) => {
    const parts = { a: { dataset: {} }, b: { textContent: line.name }, span: { textContent: "" } };
    return { id, hidden: false, dataset: { mirrors: id, empty: line.empty, only: line.only }, parts, querySelector: (selector) => parts[selector] };
  });
  globalThis.document = {
    querySelector: (selector) => (selector === "#overview-announcement" ? announcement : sources[selector.slice(1)]),
    querySelectorAll: (selector) => { assert.equal(selector, "[data-mirrors]"); return items; },
  };
  await import(`data:text/javascript;base64,${script.toString("base64")}#${sequence++}`);
  const shown = (id) => {
    const item = items.find((candidate) => candidate.id === id);
    return { hidden: item.hidden, tone: item.parts.a.dataset.tone, text: item.parts.span.textContent, title: item.parts.span.title };
  };
  const change = (id, { text, tone, isPanelHidden }) => {
    const source = sources[id];
    if (text !== undefined) source.textContent = text;
    if (tone !== undefined) source.dataset.tone = tone;
    if (isPanelHidden !== undefined) source.panel.hidden = isPanelHidden;
    for (const observer of observers) if (observer.watched.includes(source) || observer.watched.includes(source.panel)) observer.callback();
  };
  return { shown, change, announcement };
}

test("repeats the text and tone of each status and follows its changes", async () => {
  const { shown, change } = await openWindow({
    "obs-status": { name: "OBS", text: "Chưa kết nối OBS.", tone: "idle" },
    "obs-source-health": { name: "Browser Source", empty: "Chưa sao chép URL." },
  });
  assert.deepEqual(shown("obs-status"), { hidden: false, tone: "idle", text: "Chưa kết nối OBS.", title: "Chưa kết nối OBS." });
  assert.deepEqual(shown("obs-source-health"), { hidden: false, tone: "idle", text: "Chưa sao chép URL.", title: "Chưa sao chép URL." });
  change("obs-status", { text: "Đã kết nối OBS 31.", tone: "good" });
  assert.deepEqual(shown("obs-status"), { hidden: false, tone: "good", text: "Đã kết nối OBS 31.", title: "Đã kết nối OBS 31." });
});

test("leaves out a panel this profile does not use", async () => {
  const { shown, change } = await openWindow({ "simulator-status": { name: "Phiên thử", isPanelHidden: true } });
  assert.equal(shown("simulator-status").hidden, true);
  change("simulator-status", { text: "Đang có một phiên thử.", tone: "good", isPanelHidden: false });
  assert.deepEqual(shown("simulator-status"), { hidden: false, tone: "good", text: "Đang có một phiên thử.", title: "Đang có một phiên thử." });
});

test("shows activation only while it needs attention", async () => {
  const { shown, change } = await openWindow({ "activation-status": { name: "Kích hoạt", text: "Đang kiểm tra…", only: "trouble" } });
  assert.equal(shown("activation-status").hidden, true);
  change("activation-status", { text: "Nhập mã kích hoạt.", tone: "wait" });
  assert.equal(shown("activation-status").hidden, false);
  change("activation-status", { text: "Đã kích hoạt.", tone: "good" });
  assert.equal(shown("activation-status").hidden, true);
});

test("reads out trouble that starts or ends on a screen that is not open", async () => {
  const { change, announcement } = await openWindow({ "obs-source-health": { name: "Browser Source", text: "Đang kết nối.", tone: "good" } });
  assert.equal(announcement.textContent, "");
  change("obs-source-health", { text: "Đã mất kết nối.", tone: "bad" });
  assert.equal(announcement.textContent, "Browser Source: Đã mất kết nối.");
  // The minutes in the text keep counting; saying them again would talk over the operator.
  change("obs-source-health", { text: "Đã mất kết nối 1 phút trước.", tone: "bad" });
  assert.equal(announcement.textContent, "Browser Source: Đã mất kết nối.");
  change("obs-source-health", { text: "Đang kết nối.", tone: "good" });
  assert.equal(announcement.textContent, "Browser Source: Đang kết nối.");
});

test("stays silent when the panel itself is on screen and reads out its own status", async () => {
  const { change, announcement } = await openWindow({ "youtube-live-status": { name: "YouTube", tone: "good", isViewHidden: false } });
  change("youtube-live-status", { text: "Mất kết nối.", tone: "bad" });
  assert.equal(announcement.textContent, "");
});
