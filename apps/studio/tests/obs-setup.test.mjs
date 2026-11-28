import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

test("copies via native IPC and shows Browser Source status without receiving the URL", async () => {
  let click;
  let checkConnection;
  let copyDiagnostics;
  let attempts = 0;
  const copy = {
    disabled: false,
    addEventListener(event, handler) {
      assert.equal(event, "click");
      click = handler;
    },
  };
  const check = { disabled: false, addEventListener: (_, handler) => { checkConnection = handler; } };
  const diagnostics = { disabled: false, addEventListener: (_, handler) => { copyDiagnostics = handler; } };
  const status = { hidden: true, textContent: "" };
  const elements = new Map([["#obs-copy-url", copy], ["#obs-check-connection", check], ["#obs-copy-diagnostics", diagnostics], ["#obs-copy-status", status]]);
  globalThis.document = { querySelector: (selector) => elements.get(selector) };
  const connections = ["awaiting_url", "awaiting_connection", "connected"];
  globalThis.window = { __TAURI__: { core: { invoke: async (...args) => {
    if (args[0] === "obs_browser_source_status") {
      assert.equal(check.disabled, true);
      return connections.shift();
    }
    if (args[0] === "copy_obs_diagnostics_url") {
      assert.equal(diagnostics.disabled, true);
      assert.equal(check.disabled, true);
      return;
    }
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

  await checkConnection();
  assert.match(status.textContent, /Hãy sao chép URL/);
  await checkConnection();
  assert.match(status.textContent, /Chưa nhận được kết nối/);
  await checkConnection();
  assert.match(status.textContent, /đã kết nối.*mixer OBS/);
  assert.equal(check.disabled, false);
  await copyDiagnostics();
  assert.match(status.textContent, /Đã sao chép URL kiểm thử/);
  assert.equal(diagnostics.disabled, false);
});
