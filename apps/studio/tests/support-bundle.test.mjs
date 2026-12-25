import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

const script = readFileSync(new URL("../shell/support-bundle.js", import.meta.url));
let sequence = 0;

async function runWindow(invoke) {
  const element = () => ({
    hidden: true, disabled: false, textContent: "", dataset: {}, listeners: new Map(),
    addEventListener(event, callback) { this.listeners.set(event, callback); },
  });
  const button = element();
  const feedback = element();
  globalThis.document = { querySelector: (selector) => ({ "#support-export": button, "#support-feedback": feedback })[selector] };
  globalThis.window = { __TAURI__: { core: { invoke } } };
  await import(`data:text/javascript;base64,${script.toString("base64")}#support-${sequence++}`);
  return { button, feedback, click: () => button.listeners.get("click")() };
}

test("exports once per click and only when asked", async () => {
  const calls = [];
  let finish;
  const { button, feedback, click } = await runWindow((...call) => {
    calls.push(call);
    return new Promise((resolve) => { finish = resolve; });
  });
  assert.deepEqual(calls, []);
  const pending = click();
  await click();
  assert.equal(button.disabled, true);
  assert.deepEqual(calls, [["export_support_bundle"]]);
  finish(true);
  await pending;
  assert.equal(button.disabled, false);
  assert.match(feedback.textContent, /Đã xuất/);
  assert.equal(feedback.dataset.tone, "good");
});

test("closing the save dialog reports nothing", async () => {
  const { button, feedback, click } = await runWindow(async () => false);
  await click();
  assert.equal(feedback.hidden, true);
  assert.equal(button.disabled, false);
});

test("a failure is explained without showing the raw error", async () => {
  for (const [error, expected] of [
    ["support_bundle_failed", /thư mục khác/],
    ["runtime_unavailable", /chưa sẵn sàng/],
    [new Error("C:\\secret"), /^Không thể xuất gói hỗ trợ\.$/],
  ]) {
    const { button, feedback, click } = await runWindow(async () => { throw error; });
    await click();
    assert.match(feedback.textContent, expected);
    assert.equal(feedback.dataset.tone, "bad");
    assert.equal(feedback.hidden, false);
    assert.equal(button.disabled, false);
  }
});
