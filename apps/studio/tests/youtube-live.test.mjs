import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

const script = readFileSync(new URL("../shell/youtube-live.js", import.meta.url));
let sequence = 0;

const channel = (extra = {}) => ({
  availability: "ready", is_connected: true, is_connecting: false,
  selected_broadcast_title: "Đố vui tối nay", ...extra,
});
const live = (extra = {}) => ({
  phase: "idle", health: null, error_code: null, accepted_comments: 0,
  duplicate_events: 0, rejected_events: 0, invalid_events: 0, pages_read: 0,
  quota_units_estimate: 0, daily_quota_units: 10000, ...extra,
});

async function runWindow(handler) {
  const ids = ["live", "live-status", "live-counts", "live-quota", "live-start", "live-stop", "live-feedback"];
  const elements = new Map(ids.map((id) => [id, {
    hidden: false,
    disabled: false,
    textContent: "",
    listeners: new Map(),
    addEventListener(event, callback) { this.listeners.set(event, callback); },
  }]));
  const selectors = Object.fromEntries(ids.map((id) => [`#youtube-${id}`, id]));
  globalThis.document = { querySelector: (selector) => elements.get(selectors[selector]) };
  const calls = [];
  const windowListeners = new Map();
  globalThis.window = {
    __TAURI__: { core: { invoke: async (command, args) => { calls.push(command); return handler(command, args); } } },
    addEventListener: (event, callback) => windowListeners.set(event, callback),
  };
  await import(`data:text/javascript;base64,${script.toString("base64")}#${sequence++}`);
  const element = (id) => elements.get(id);
  return { calls, element, windowListeners, click: (id) => element(id).listeners.get("click")() };
}

const answer = (state) => (command) => (command === "youtube_status" ? state.channel : state.live);

test("is ready only when a channel is connected and a broadcast is picked", async () => {
  const ready = await runWindow(answer({ channel: channel(), live: live() }));
  assert.equal(ready.element("live-start").disabled, false);
  assert.match(ready.element("live-status").textContent, /Sẵn sàng đọc chat của: Đố vui tối nay/);

  const noBroadcast = await runWindow(answer({
    channel: channel({ selected_broadcast_title: null }), live: live() }));
  assert.equal(noBroadcast.element("live-start").disabled, true);
  assert.match(noBroadcast.element("live-status").textContent, /chọn một buổi live/);

  const notConnected = await runWindow(answer({
    channel: channel({ is_connected: false }), live: live() }));
  assert.equal(notConnected.element("live-start").disabled, true);
  assert.match(notConnected.element("live-status").textContent, /kết nối kênh YouTube trước/);
});

test("the section disappears in the Simulator profile", async () => {
  const { element } = await runWindow(answer({
    channel: channel({ availability: "simulator_profile" }), live: live() }));
  assert.equal(element("live").hidden, true);
});

test("starts reading, then shows the counts and offers Stop", async () => {
  const state = { channel: channel(), live: live() };
  const { element, click, calls } = await runWindow((command) => {
    if (command === "start_youtube_live") {
      state.live = live({ phase: "running", health: "connected", accepted_comments: 3, duplicate_events: 1, pages_read: 2 });
      return state.live;
    }
    return command === "youtube_status" ? state.channel : state.live;
  });
  await click("live-start");
  assert.ok(calls.includes("start_youtube_live"));
  assert.equal(element("live-status").textContent, "Đang đọc chat YouTube (kết nối tốt).");
  assert.match(element("live-counts").textContent, /Đã nhận 3 bình luận · 1 lặp/);
  assert.equal(element("live-stop").hidden, false);
  assert.equal(element("live-start").disabled, true);
});

test("explains why starting was refused without echoing anything unknown", async () => {
  const { element, click } = await runWindow((command) => {
    if (command === "start_youtube_live") throw "youtube_live_preflight_blocked";
    return command === "youtube_status" ? channel() : live();
  });
  await click("live-start");
  assert.match(element("live-feedback").textContent, /Chưa đủ điều kiện bắt đầu buổi live/);

  const unknown = await runWindow((command) => {
    if (command === "start_youtube_live") throw "token=ya29.secret";
    return command === "youtube_status" ? channel() : live();
  });
  await unknown.click("live-start");
  assert.ok(!unknown.element("live-feedback").textContent.includes("ya29"));
});

test("tells the person what to do for each way the reader can stop", async () => {
  const cases = [
    [live({ phase: "ended" }), /Buổi live đã kết thúc/],
    [live({ phase: "stopped" }), /Đã dừng đọc chat/],
    [live({ phase: "failed", error_code: "unauthorized" }), /kết nối lại YouTube/],
    [live({ phase: "failed", error_code: "session_closed" }), /Phiên chơi đã đóng/],
    [live({ phase: "failed", error_code: "session_source_conflict" }), /thuộc về một buổi live khác/],
    [live({ phase: "failed", error_code: "engine_unavailable" }), /Engine cục bộ không phản hồi/],
    [live({ phase: "running", health: "reconnecting", error_code: "quota_exceeded" }), /hết hạn mức/],
    [live({ phase: "failed", error_code: "something_new" }), /Gặp lỗi khi đọc chat/],
  ];
  for (const [state, expected] of cases) {
    const { element } = await runWindow(answer({ channel: channel(), live: state }));
    assert.match(element("live-status").textContent, expected);
  }
});

test("Stop asks the host to stop and then re-reads the state", async () => {
  const state = { channel: channel(), live: live({ phase: "running", health: "connected" }) };
  const { element, click, calls } = await runWindow((command) => {
    if (command === "stop_youtube_live") state.live = live({ phase: "stopped" });
    return command === "youtube_status" ? state.channel : state.live;
  });
  assert.equal(element("live-stop").hidden, false);
  await click("live-stop");
  assert.ok(calls.includes("stop_youtube_live"));
  assert.equal(element("live-status").textContent, "Đã dừng đọc chat.");
  assert.equal(element("live-stop").hidden, true);
});

test("a malformed status never enables Start", async () => {
  const { element } = await runWindow(answer({ channel: channel(), live: { phase: "weird" } }));
  assert.equal(element("live-start").disabled, true);
  assert.match(element("live-status").textContent, /Không thể đọc trạng thái/);
});

test("refreshes when the window regains focus", async () => {
  const state = { channel: channel({ selected_broadcast_title: null }), live: live() };
  const { element, windowListeners } = await runWindow(answer(state));
  assert.equal(element("live-start").disabled, true);
  state.channel = channel();
  await windowListeners.get("focus")();
  assert.equal(element("live-start").disabled, false);
});

test("shows the connection health while reading", async () => {
  for (const [health, text] of [["connected", /kết nối tốt/], ["degraded", /chập chờn/], ["reconnecting", /đang nối lại/]]) {
    const { element } = await runWindow(answer({ channel: channel(), live: live({ phase: "running", health }) }));
    assert.match(element("live-status").textContent, text, health);
  }
  const unknown = await runWindow(answer({ channel: channel(), live: live({ phase: "running", health: "<b>x</b>" }) }));
  assert.equal(unknown.element("live-status").textContent, "Đang đọc chat YouTube.");
});

test("estimates the quota used and warns before the daily limit", async () => {
  const idle = await runWindow(answer({ channel: channel(), live: live() }));
  assert.equal(idle.element("live-quota").textContent, "");

  const some = await runWindow(answer({ channel: channel(),
    live: live({ phase: "running", health: "connected", pages_read: 120, quota_units_estimate: 600 }) }));
  assert.match(some.element("live-quota").textContent, /khoảng 600\/10\.000 đơn vị/);
  assert.doesNotMatch(some.element("live-quota").textContent, /Sắp hết/);

  const near = await runWindow(answer({ channel: channel(),
    live: live({ phase: "running", health: "connected", pages_read: 1700, quota_units_estimate: 8500 }) }));
  assert.match(near.element("live-quota").textContent, /Sắp hết hạn mức/);
});

test("rejects a status without the quota fields", async () => {
  const { element } = await runWindow(answer({ channel: channel(),
    live: { ...live(), quota_units_estimate: undefined } }));
  assert.match(element("live-status").textContent, /Không thể đọc trạng thái/);
});
