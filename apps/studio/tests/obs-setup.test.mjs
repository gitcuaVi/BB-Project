import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

test("copies via native IPC and shows Browser Source status without receiving the URL", async () => {
  let click;
  let checkConnection;
  let copyDiagnostics;
  let confirmPlayback;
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
  const confirm = { disabled: false, textContent: "", addEventListener: (_, handler) => { confirmPlayback = handler; } };
  const status = { hidden: true, textContent: "", dataset: {} };
  const elements = new Map([["#obs-copy-url", copy], ["#obs-check-connection", check], ["#obs-copy-diagnostics", diagnostics], ["#obs-copy-status", status], ["#obs-confirm-playback", confirm]]);
  globalThis.document = { querySelector: (selector) => elements.get(selector) };
  const connections = ["awaiting_url", "awaiting_connection", "connected"];
  const confirmations = [];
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
    if (args[0] === "set_obs_playback_confirmation") {
      assert.equal(confirm.disabled, true);
      assert.equal(typeof args[1]?.confirmed, "boolean");
      confirmations.push(args[1].confirmed);
      if (confirmations.length === 1) throw "obs_browser_source_disconnected";
      return args[1].confirmed ? "playback_confirmed" : "connected";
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
  assert.equal(status.dataset.tone, "bad");
  assert.equal(copy.disabled, false);
  await click();
  assert.match(status.textContent, /Đã sao chép URL/);
  assert.equal(status.dataset.tone, "good");
  assert.equal(status.hidden, false);
  assert.equal(copy.disabled, false);

  await checkConnection();
  assert.match(status.textContent, /Hãy sao chép URL/);
  await checkConnection();
  assert.match(status.textContent, /Chưa nhận được kết nối/);
  assert.equal(status.dataset.tone, "wait");
  await checkConnection();
  assert.match(status.textContent, /đã kết nối.*mixer OBS/);
  assert.equal(status.dataset.tone, "good");
  assert.equal(check.disabled, false);
  await copyDiagnostics();
  assert.match(status.textContent, /Đã sao chép URL kiểm thử/);
  assert.equal(diagnostics.disabled, false);
  await confirmPlayback();
  assert.match(status.textContent, /Hãy kết nối Browser Source/);
  await confirmPlayback();
  assert.match(status.textContent, /Đã xác nhận hình và âm OBS/);
  assert.equal(confirm.textContent, "Bỏ xác nhận hình và âm");
  await confirmPlayback();
  assert.equal(confirm.textContent, "Xác nhận đã kiểm hình và âm");
  assert.deepEqual(confirmations, [true, true, false]);
});
