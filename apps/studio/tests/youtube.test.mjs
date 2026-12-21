import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

const script = readFileSync(new URL("../shell/youtube.js", import.meta.url));
let sequence = 0;
const status = (is_connected, extra = {}) => ({
  availability: "ready", is_connected, is_connecting: false, ...extra,
});

async function runWindow(invoke) {
  const ids = ["status", "connect", "cancel", "disconnect", "feedback"];
  const elements = new Map(ids.map((id) => [id, {
    hidden: false,
    disabled: false,
    textContent: "",
    listeners: new Map(),
    addEventListener(event, callback) { this.listeners.set(event, callback); },
  }]));
  const selectors = Object.fromEntries(ids.map((id) => [`#youtube-${id}`, id]));
  globalThis.document = { querySelector: (selector) => elements.get(selectors[selector]) };
  const windowListeners = new Map();
  const window = {
    __TAURI__: { core: { invoke } },
    confirm: () => true,
    addEventListener: (event, callback) => windowListeners.set(event, callback),
  };
  globalThis.window = window;
  await import(`data:text/javascript;base64,${script.toString("base64")}#${sequence++}`);
  const element = (id) => elements.get(id);
  const click = (id) => element(id).listeners.get("click")();
  return { window, windowListeners, element, click };
}

test("explains why connecting is unavailable and keeps every action off", async () => {
  for (const [availability, expected] of [
    ["not_configured", /chưa được cấu hình client ID/],
    ["simulator_profile", /Simulator không kết nối nền tảng thật/],
  ]) {
    const { element } = await runWindow(async () => status(false, { availability }));
    assert.match(element("status").textContent, expected);
    assert.equal(element("connect").disabled, true);
    assert.equal(element("disconnect").disabled, true);
  }
});

test("waits for the browser, offers cancel and ignores a second click", async () => {
  const calls = [];
  let finish;
  const { element, click } = await runWindow(async (command) => {
    calls.push(command);
    if (command === "youtube_status") return status(false);
    return new Promise((resolve) => { finish = resolve; });
  });
  assert.equal(element("connect").disabled, false);
  assert.equal(element("cancel").hidden, true);

  const pending = click("connect");
  assert.match(element("status").textContent, /Đang chờ bạn hoàn tất đăng nhập/);
  assert.equal(element("cancel").hidden, false);
  assert.equal(element("connect").disabled, true);
  await click("connect");
  assert.deepEqual(calls, ["youtube_status", "connect_youtube"]);

  finish(status(true));
  await pending;
  assert.equal(element("status").textContent, "Đã kết nối kênh YouTube.");
  assert.equal(element("connect").textContent, "Kết nối lại");
  assert.equal(element("cancel").hidden, true);
  assert.equal(element("disconnect").disabled, false);
});

test("cancel reaches the host and the person sees that the sign-in was cancelled", async () => {
  const calls = [];
  let fail;
  const { element, click } = await runWindow(async (command) => {
    calls.push(command);
    if (command === "youtube_status") return status(false);
    if (command === "connect_youtube") return new Promise((_, reject) => { fail = reject; });
    return undefined;
  });
  const pending = click("connect");
  await click("cancel");
  fail("youtube_connect_cancelled");
  await pending;
  assert.deepEqual(calls, ["youtube_status", "connect_youtube", "cancel_youtube_connect", "youtube_status"]);
  assert.equal(element("feedback").textContent, "Đã hủy kết nối YouTube.");
  assert.equal(element("status").textContent, "Chưa kết nối kênh YouTube.");
  assert.equal(element("connect").disabled, false);
});

test("shows a safe message for a refused sign-in without echoing the error", async () => {
  const { element, click } = await runWindow(async (command) => {
    if (command === "youtube_status") return status(false);
    throw "youtube_oauth_denied";
  });
  await click("connect");
  assert.match(element("feedback").textContent, /từ chối quyền truy cập YouTube/);

  const unknown = await runWindow(async (command) => {
    if (command === "youtube_status") return status(false);
    throw "access_token=ya29.secret";
  });
  await unknown.click("connect");
  assert.ok(!unknown.element("feedback").textContent.includes("ya29"));
});

test("disconnect needs confirmation and tells whether Google confirmed the revocation", async () => {
  const calls = [];
  const reports = [
    { status: status(false), revocation: "not_confirmed" },
    { status: status(false), revocation: "revoked" },
  ];
  const { window, element, click } = await runWindow(async (command) => {
    calls.push(command);
    return command === "disconnect_youtube" ? reports.shift() : status(true);
  });
  window.confirm = () => false;
  await click("disconnect");
  assert.deepEqual(calls, ["youtube_status"]);

  window.confirm = () => true;
  await click("disconnect");
  assert.match(element("feedback").textContent, /chưa xác nhận được với Google/);
  assert.equal(element("status").textContent, "Chưa kết nối kênh YouTube.");
  assert.equal(element("disconnect").disabled, true);
});

test("a malformed status or report never enables an action", async () => {
  const bad = await runWindow(async () => ({ availability: "ready" }));
  assert.equal(bad.element("connect").disabled, true);
  assert.equal(bad.element("feedback").hidden, false);

  const { element, click } = await runWindow(async (command) => (
    command === "disconnect_youtube" ? { status: status(false), revocation: "other" } : status(true)));
  await click("disconnect");
  assert.equal(element("feedback").hidden, false);
  assert.equal(element("status").textContent, "Đã kết nối kênh YouTube.");
});

test("refreshes the status when the window regains focus", async () => {
  let connected = false;
  const { windowListeners, element } = await runWindow(async () => status(connected));
  assert.equal(element("status").textContent, "Chưa kết nối kênh YouTube.");
  connected = true;
  await windowListeners.get("focus")();
  assert.equal(element("status").textContent, "Đã kết nối kênh YouTube.");
});
