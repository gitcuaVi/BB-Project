import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

const script = readFileSync(new URL("../shell/youtube.js", import.meta.url));
let sequence = 0;
const status = (is_connected, extra = {}) => ({
  availability: "ready", is_connected, is_connecting: false, selected_broadcast_title: null, ...extra,
});

async function runWindow(invoke) {
  const makeElement = () => ({
    hidden: false,
    disabled: false,
    textContent: "",
    dataset: {},
    children: [],
    listeners: new Map(),
    addEventListener(event, callback) { this.listeners.set(event, callback); },
    append(...nodes) { this.children.push(...nodes); },
    replaceChildren(...nodes) { this.children = nodes; },
  });
  const ids = ["status", "connect", "cancel", "disconnect", "pick", "broadcasts", "feedback"];
  const elements = new Map(ids.map((id) => [id, makeElement()]));
  const selectors = Object.fromEntries(ids.map((id) => [`#youtube-${id}`, id]));
  globalThis.document = {
    querySelector: (selector) => elements.get(selectors[selector]),
    createElement: () => makeElement(),
  };
  const windowListeners = new Map();
  const window = {
    __TAURI__: { core: { invoke } },
    askConfirmation: async () => true,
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
    assert.equal(element("status").dataset.tone, "idle");
    assert.equal(element("connect").disabled, true);
    assert.equal(element("disconnect").disabled, true);
    assert.deepEqual([element("pick").hidden, element("disconnect").hidden], [true, true]);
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
  assert.equal(element("status").dataset.tone, "wait");
  assert.equal(element("cancel").hidden, false);
  assert.equal(element("connect").disabled, true);
  await click("connect");
  assert.deepEqual(calls, ["youtube_status", "connect_youtube"]);

  finish(status(true));
  await pending;
  assert.equal(element("status").textContent, "Đã kết nối kênh YouTube.");
  assert.equal(element("status").dataset.tone, "good");
  // The lit button is always the next step.
  assert.deepEqual([element("connect").className, element("pick").className], ["", "primary"]);
  assert.equal(element("connect").textContent, "Kết nối lại");
  assert.equal(element("cancel").hidden, true);
  assert.equal(element("disconnect").disabled, false);
  assert.deepEqual([element("pick").hidden, element("disconnect").hidden], [false, false]);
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
  assert.equal(element("feedback").dataset.tone, "idle");
  assert.deepEqual([element("connect").className, element("pick").className], ["primary", ""]);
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
  assert.equal(element("feedback").dataset.tone, "bad");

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
  window.askConfirmation = async () => false;
  await click("disconnect");
  assert.deepEqual(calls, ["youtube_status"]);

  window.askConfirmation = async () => true;
  await click("disconnect");
  assert.match(element("feedback").textContent, /chưa xác nhận được với Google/);
  assert.equal(element("status").textContent, "Chưa kết nối kênh YouTube.");
  assert.equal(element("disconnect").disabled, true);
  assert.equal(element("disconnect").hidden, true);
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

const choices = [
  { broadcast_id: "b-live", title: "Đố vui tối nay", unavailable_reason: null },
  { broadcast_id: "b-test", title: "Buổi thử", unavailable_reason: "youtube_discovery_not_live" },
];

test("offers a broadcast and disconnecting only while a channel is connected", async () => {
  const idle = await runWindow(async () => status(false));
  assert.equal(idle.element("pick").disabled, true);
  assert.deepEqual([idle.element("pick").hidden, idle.element("disconnect").hidden], [true, true]);
  const connected = await runWindow(async () => status(true));
  assert.equal(connected.element("pick").disabled, false);
  // Signing in again keeps the row of buttons in place.
  const again = await runWindow(async () => status(true, { is_connecting: true }));
  assert.deepEqual([again.element("pick").hidden, again.element("disconnect").hidden], [false, false]);
  assert.equal(again.element("disconnect").disabled, true);
});

test("lists active broadcasts, explains the ones that cannot be picked and selects by id", async () => {
  const calls = [];
  const { element, click } = await runWindow(async (command, args) => {
    calls.push([command, args]);
    if (command === "list_youtube_broadcasts") return choices;
    if (command === "select_youtube_broadcast") {
      return status(true, { selected_broadcast_title: "Đố vui tối nay" });
    }
    return status(true);
  });
  await click("pick");
  const items = element("broadcasts").children;
  assert.equal(element("broadcasts").hidden, false);
  assert.equal(items.length, 2);
  assert.equal(items[0].children[0].textContent, "Đố vui tối nay");
  assert.equal(items[0].children[0].disabled, false);
  assert.equal(items[1].children[0].disabled, true);
  assert.match(items[1].children[1].textContent, /chưa phát công khai/);

  await items[0].children[0].listeners.get("click")();
  assert.deepEqual(calls.at(-1), ["select_youtube_broadcast", { broadcastId: "b-live" }]);
  assert.match(element("status").textContent, /Buổi live đã chọn: Đố vui tối nay/);
  assert.equal(element("broadcasts").hidden, true);
  assert.equal(element("feedback").textContent, "Đã chọn buổi live.");
  assert.equal(element("feedback").dataset.tone, "good");
  assert.equal(element("pick").className, "");
});

test("an empty list tells the person to go live first", async () => {
  const { element, click } = await runWindow(async (command) => (
    command === "list_youtube_broadcasts" ? [] : status(true)));
  await click("pick");
  assert.equal(element("broadcasts").hidden, true);
  assert.match(element("feedback").textContent, /Không có buổi live nào đang phát/);
  assert.equal(element("feedback").dataset.tone, "wait");
});

test("a failed list shows a safe message and a bad entry never half-renders", async () => {
  const quota = await runWindow(async (command) => {
    if (command === "list_youtube_broadcasts") throw "youtube_discovery_quota_exceeded";
    return status(true);
  });
  await quota.click("pick");
  assert.match(quota.element("feedback").textContent, /hết hạn mức/);
  assert.equal(quota.element("broadcasts").hidden, true);

  const bad = await runWindow(async (command) => (
    command === "list_youtube_broadcasts"
      ? [choices[0], { broadcast_id: 7, title: "x", unavailable_reason: null }]
      : status(true)));
  await bad.click("pick");
  assert.equal(bad.element("broadcasts").children.length, 0);
  assert.equal(bad.element("feedback").hidden, false);
});

test("a broadcast that ended meanwhile clears the list and keeps the old choice", async () => {
  const { element, click } = await runWindow(async (command) => {
    if (command === "list_youtube_broadcasts") return choices;
    if (command === "select_youtube_broadcast") throw "youtube_broadcast_unavailable";
    return status(true, { selected_broadcast_title: "Buổi cũ" });
  });
  await click("pick");
  await element("broadcasts").children[0].children[0].listeners.get("click")();
  assert.match(element("feedback").textContent, /không còn đang phát/);
  assert.equal(element("broadcasts").hidden, true);
  assert.match(element("status").textContent, /Buổi cũ/);
});
