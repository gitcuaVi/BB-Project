import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

const script = readFileSync(new URL("../shell/browser-source-health.js", import.meta.url));
let sequence = 0;

async function runWindow(handler) {
  const line = { textContent: "", dataset: {} };
  globalThis.document = { querySelector: (selector) => (selector === "#obs-source-health" ? line : null) };
  globalThis.window = {
    __TAURI__: { core: { invoke: async (command) => handler(command) } },
    addEventListener: () => {},
  };
  await import(`data:text/javascript;base64,${script.toString("base64")}#${sequence++}`);
  return line;
}

const health = (extra) => ({ link: "connected", reconnects: 0, offline_for_ms: null, ...extra });

test("stays quiet until a URL has been handed to OBS", async () => {
  const line = await runWindow(() => health({ link: "awaiting_url" }));
  assert.equal(line.textContent, "");
});

test("tells the operator OBS has not opened the URL yet", async () => {
  const line = await runWindow(() => health({ link: "never_connected" }));
  assert.match(line.textContent, /chưa mở Browser Source/);
});

test("warns loudly when the source drops, with how long ago", async () => {
  const line = await runWindow(() => health({ link: "offline", offline_for_ms: 75_000 }));
  assert.match(line.textContent, /mất kết nối 1 phút 15 giây trước/);
  assert.match(line.textContent, /làm mới nó trong OBS/);
  assert.equal(line.dataset.link, "offline");
});

test("counts reloads once the source is back", async () => {
  assert.equal((await runWindow(() => health())).textContent, "Browser Source đang kết nối.");
  const reloaded = await runWindow(() => health({ reconnects: 2 }));
  assert.match(reloaded.textContent, /tải lại hoặc nối lại 2 lần/);
});

test("rejects data of the wrong shape and survives a failed read", async () => {
  for (const bad of [null, health({ link: "<b>" }), health({ reconnects: -1 }), health({ offline_for_ms: "1" })]) {
    const line = await runWindow(() => bad);
    assert.match(line.textContent, /Không thể đọc tình trạng/, JSON.stringify(bad));
  }
  const failed = await runWindow(() => { throw new Error("boom"); });
  assert.match(failed.textContent, /Không thể đọc tình trạng/);
});
