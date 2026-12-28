import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

const script = readFileSync(new URL("../shell/public-settings.js", import.meta.url));
let sequence = 0;
const stored = { audio_volume_percent: 100, raw_comment_retention_hours: 0, completed_session_retention_hours: 720 };

async function runWindow(invoke) {
  const ids = { "#settings-form": "form", "#settings-status": "status", "#settings-feedback": "feedback",
    "#settings-save": "save", "#settings-volume": "volume", "#settings-raw-retention": "raw",
    "#settings-session-retention": "session", "#settings-export": "export", "#settings-reset": "reset" };
  const elements = new Map(Object.values(ids).map((id) => [id, {
    hidden: true, disabled: false, value: "", textContent: "", dataset: {}, listeners: new Map(),
    addEventListener(event, callback) { this.listeners.set(event, callback); },
  }]));
  globalThis.document = { querySelector: (selector) => elements.get(ids[selector]) };
  const window = { __TAURI__: { core: { invoke } }, askConfirmation: async () => true };
  globalThis.window = window;
  await import(`data:text/javascript;base64,${script.toString("base64")}#${sequence++}`);
  const element = (id) => elements.get(id);
  const click = (id) => element(id).listeners.get("click")();
  return { window, element, click, submit: () => element("form").listeners.get("submit")({ preventDefault() {} }) };
}

test("shows stored values and saves camelCase numbers once", async () => {
  const calls = [];
  let finish;
  const { element, submit } = await runWindow(async (command, args) => {
    calls.push([command, args]);
    if (command === "public_settings") return stored;
    return new Promise((resolve) => { finish = resolve; });
  });
  assert.equal(element("volume").value, "100");
  assert.equal(element("session").value, "720");
  assert.equal(element("status").textContent, "Đang dùng cài đặt lưu trên máy này.");
  assert.equal(element("status").dataset.tone, "idle");
  element("volume").value = "35";
  const pending = submit();
  await submit();
  assert.equal(element("save").disabled, true);
  assert.deepEqual(calls.slice(1), [["save_public_settings", {
    audioVolumePercent: 35, rawCommentRetentionHours: 0, completedSessionRetentionHours: 720,
  }]]);
  finish({ ...stored, audio_volume_percent: 35 });
  await pending;
  assert.equal(element("volume").value, "35");
  assert.equal(element("save").disabled, false);
  assert.equal(element("status").textContent, "Đã lưu cài đặt.");
  assert.equal(element("status").dataset.tone, "good");
});

test("rejects non-integer input locally and reports a native rejection safely", async () => {
  const calls = [];
  const { element, submit } = await runWindow(async (command) => {
    calls.push(command);
    if (command === "public_settings") return stored;
    throw "settings_invalid";
  });
  element("volume").value = "12.5";
  await submit();
  assert.equal(element("feedback").hidden, false);
  assert.deepEqual(calls, ["public_settings"]);
  element("volume").value = "500";
  await submit();
  assert.match(element("feedback").textContent, /ngoài phạm vi/);
  assert.deepEqual(calls, ["public_settings", "save_public_settings"]);
});

test("export reports success, stays quiet on cancel and blocks other actions meanwhile", async () => {
  const calls = [];
  let finish;
  const { element, click } = await runWindow(async (command) => {
    calls.push(command);
    if (command === "public_settings") return stored;
    return new Promise((resolve) => { finish = resolve; });
  });
  const before = element("status").textContent;
  const pending = click("export");
  assert.equal(element("reset").disabled, true);
  assert.equal(element("save").disabled, true);
  await click("export");
  finish(false);
  await pending;
  assert.equal(element("status").textContent, before);
  const second = click("export");
  finish(true);
  await second;
  assert.match(element("status").textContent, /không chứa khóa API/);
  assert.deepEqual(calls, ["public_settings", "export_public_settings", "export_public_settings"]);
});

test("reset needs confirmation and renders the defaults Engine returns", async () => {
  const calls = [];
  const { window, element, click } = await runWindow(async (command) => {
    calls.push(command);
    return command === "public_settings" ? { ...stored, audio_volume_percent: 10 } : stored;
  });
  window.askConfirmation = async () => false;
  await click("reset");
  assert.deepEqual(calls, ["public_settings"]);
  window.askConfirmation = async () => true;
  await click("reset");
  assert.deepEqual(calls, ["public_settings", "reset_public_settings"]);
  assert.equal(element("volume").value, "100");
  assert.match(element("status").textContent, /mặc định/);
});

test("a malformed native view is not rendered", async () => {
  const { element } = await runWindow(async () => ({ ...stored, audio_volume_percent: "loud" }));
  assert.equal(element("feedback").hidden, false);
  assert.equal(element("volume").value, "");
});
