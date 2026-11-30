import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

const script = readFileSync(new URL("../shell/round-control.js", import.meta.url));
let sequence = 0;

function view(round_state, round_sequence, actions, needs_recovery = false) {
  return {
    cursor: { session_id: "session-1", session_revision: 1, round_sequence },
    session_state: "active",
    round_state, actions, needs_recovery,
  };
}

async function runWindow(invoke) {
  const elements = new Map(["status", "feedback", "prepare", "start", "close", "skip"].map((id) => [id, {
    hidden: true,
    addEventListener(_event, callback) { this.click = callback; },
  }]));
  const document = new EventTarget();
  document.hidden = false;
  document.querySelector = (selector) => elements.get(selector.slice("#round-control-".length));
  const window = {
    __TAURI__: { core: { invoke } },
    confirm: () => true,
    setTimeout(callback) { this.refresh = callback; return 1; },
    clearTimeout() { this.refresh = null; },
  };
  globalThis.document = document;
  globalThis.window = window;
  await import(`data:text/javascript;base64,${script.toString("base64")}#${sequence++}`);
  return { window, element: (id) => elements.get(id) };
}

test("renders Engine actions and sends only one command using the displayed cursor", async () => {
  const idle = view("idle", 0, ["prepare"]);
  let finish;
  const calls = [];
  const { window, element } = await runWindow(async (command, args) => {
    if (command === "round_control_status") return idle;
    calls.push([command, args]);
    return new Promise((resolve) => { finish = resolve; });
  });
  assert.equal(element("prepare").disabled, false);
  assert.equal(element("start").disabled, true);
  const pending = element("prepare").click();
  await element("prepare").click();
  assert.equal(element("prepare").disabled, true);
  assert.deepEqual(calls, [["apply_round_control", { cursor: idle.cursor, action: "prepare" }]]);
  finish(view("preparing", 1, ["start", "skip"]));
  await pending;
  assert.equal(element("start").disabled, false);
  window.confirm = () => false;
  await element("skip").click();
  assert.equal(calls.length, 1);
});

test("refreshes after rejection and follows the recovery actions provided by Engine", async () => {
  let current = view("preparing", 1, ["start", "skip"]);
  const calls = [];
  const { window, element } = await runWindow(async (command, args) => {
    if (command === "round_control_status") return current;
    calls.push(args);
    if (args.action === "start") throw "round_control_changed";
    return view("idle", 2, ["prepare"]);
  });
  await element("start").click();
  assert.equal(element("start").disabled, true);
  assert.match(element("feedback").textContent, /Vòng đã thay đổi/);
  current = view("preparing", 1, ["skip"], true);
  await window.refresh();
  assert.equal(element("skip").disabled, false);
  assert.match(element("status").textContent, /gián đoạn/);
  await element("skip").click();
  assert.deepEqual(calls.map(({ action }) => action), ["start", "skip"]);
  assert.equal(element("prepare").disabled, false);
});
