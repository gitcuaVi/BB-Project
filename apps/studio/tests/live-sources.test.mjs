import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

const script = readFileSync(new URL("../shell/live-sources.js", import.meta.url));
let sequence = 0;

async function runWindow(handler) {
  const status = { textContent: "", dataset: {} };
  const list = {
    children: [],
    replaceChildren(...items) { this.children = items; },
  };
  const elements = { "#live-sources-status": status, "#live-sources-list": list };
  globalThis.document = {
    querySelector: (selector) => elements[selector],
    createElement: () => ({ textContent: "", dataset: {} }),
  };
  globalThis.window = {
    __TAURI__: { core: { invoke: async (command) => handler(command) } },
    addEventListener: () => {},
  };
  await import(`data:text/javascript;base64,${script.toString("base64")}#${sequence++}`);
  return { status, items: () => list.children.map((item) => item.textContent), tones: () => list.children.map((item) => item.dataset.tone) };
}

test("says no source is reading before any platform reports", async () => {
  const { status, items } = await runWindow(() => []);
  assert.match(status.textContent, /Chưa có nguồn nào đang đọc chat/);
  assert.deepEqual(items(), []);
});

test("lists each platform with its health in Vietnamese", async () => {
  const { status, items, tones } = await runWindow(() => [
    { platform: "youtube", status: "connected" },
    { platform: "tiktok", status: "reconnecting" },
  ]);
  assert.deepEqual(tones(), ["good", "wait"]);
  assert.equal(status.dataset.tone, "good");
  assert.deepEqual(items(), ["YouTube — Đang đọc chat", "TikTok — Đang nối lại"]);
  assert.match(status.textContent, /Ít nhất một nguồn đang đọc chat/);
});

test("explains a known error code and flags a source that needs action", async () => {
  const { status, items } = await runWindow(() => [
    { platform: "youtube", status: "unauthorized", error_code: "credentials_expired" },
  ]);
  assert.equal(items()[0], "YouTube — Bị từ chối quyền truy cập. Phiên đăng nhập đã hết hạn. Hãy kết nối lại.");
  assert.match(status.textContent, /cần bạn xử lý/);
  assert.equal(status.dataset.tone, "bad");
});

test("never shows an error code it does not know", async () => {
  const { items } = await runWindow(() => [
    { platform: "youtube", status: "degraded", error_code: "token_abc123_secret" },
  ]);
  assert.equal(items()[0], "YouTube — Chậm hoặc chập chờn");
});

test("a source that ended is not counted as reading", async () => {
  const { status } = await runWindow(() => [{ platform: "youtube", status: "disconnected" }]);
  assert.match(status.textContent, /Chưa có nguồn nào đang đọc chat/);
});

test("rejects data of the wrong shape instead of rendering it", async () => {
  for (const bad of [
    "x", { platform: "youtube" }, [{ platform: "evil", status: "connected" }],
    [{ platform: "youtube", status: "<img>" }], [{ platform: "youtube", status: "connected", error_code: 5 }],
    Array.from({ length: 9 }, () => ({ platform: "youtube", status: "connected" })),
  ]) {
    const { status, items } = await runWindow(() => bad);
    assert.match(status.textContent, /Không thể đọc tình trạng/, JSON.stringify(bad));
    assert.deepEqual(items(), []);
  }
});

test("reports a failed read without throwing", async () => {
  const { status } = await runWindow(() => { throw new Error("boom"); });
  assert.match(status.textContent, /Không thể đọc tình trạng/);
});
