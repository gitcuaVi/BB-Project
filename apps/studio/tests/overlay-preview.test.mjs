import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

const script = readFileSync(new URL("../shell/overlay-preview.js", import.meta.url));

test("opens the native preview once per click and allows retry after a failure", async () => {
  const open = { addEventListener(_event, callback) { this.click = callback; } };
  const feedback = { hidden: true };
  const calls = [];
  let rejectOpen;
  globalThis.document = {
    querySelector: (selector) => selector === "#overlay-preview-open" ? open : feedback,
  };
  globalThis.window = { __TAURI__: { core: { invoke(command) {
    calls.push(command);
    if (calls.length === 1) return new Promise((_resolve, reject) => { rejectOpen = reject; });
    return Promise.resolve();
  } } } };
  await import(`data:text/javascript;base64,${script.toString("base64")}`);

  const pending = open.click();
  await open.click();
  assert.equal(open.disabled, true);
  assert.deepEqual(calls, ["open_overlay_preview"]);
  rejectOpen("preview_unavailable");
  await pending;
  assert.equal(feedback.hidden, false);
  assert.equal(open.disabled, false);
  await open.click();
  assert.deepEqual(calls, ["open_overlay_preview", "open_overlay_preview"]);
  assert.equal(feedback.hidden, true);
});
