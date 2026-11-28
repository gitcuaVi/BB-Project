import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

test("copies via native IPC and reports clipboard failure without receiving the URL", async () => {
  let click;
  let attempts = 0;
  const copy = {
    disabled: false,
    addEventListener(event, handler) {
      assert.equal(event, "click");
      click = handler;
    },
  };
  const status = { hidden: true, textContent: "" };
  globalThis.document = { querySelector: (selector) => selector === "#obs-copy-url" ? copy : status };
  globalThis.window = { __TAURI__: { core: { invoke: async (...args) => {
    assert.deepEqual(args, ["copy_obs_browser_source"]);
    assert.equal(copy.disabled, true);
    attempts += 1;
    if (attempts === 1) throw "obs_clipboard_unavailable";
  } } } };
  const script = readFileSync(new URL("../shell/obs-setup.js", import.meta.url));
  await import(`data:text/javascript;base64,${script.toString("base64")}`);

  await click();
  assert.match(status.textContent, /Không thể sao chép/);
  assert.equal(copy.disabled, false);
  await click();
  assert.match(status.textContent, /Đã sao chép URL/);
  assert.equal(status.hidden, false);
  assert.equal(copy.disabled, false);
});
