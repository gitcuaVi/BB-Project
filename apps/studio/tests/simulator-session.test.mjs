import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

const script = readFileSync(new URL("../shell/simulator-session.js", import.meta.url));
let sequence = 0;

async function runWindow(invoke) {
  const elements = new Map(["session", "status", "feedback", "start", "abort"].map((id) => [id, {
    hidden: true,
    listeners: new Map(),
    addEventListener(event, callback) { this.listeners.set(event, callback); },
  }]));
  const window = new EventTarget();
  window.__TAURI__ = { core: { invoke } };
  window.confirm = () => true;
  globalThis.window = window;
  globalThis.document = { querySelector: (selector) => elements.get(selector.slice("#simulator-".length)) };
  await import(`data:text/javascript;base64,${script.toString("base64")}#${sequence++}`);
  return { window, element: (id) => elements.get(id) };
}

test("keeps test controls hidden for the live profile", async () => {
  const { element } = await runWindow(async (command) => {
    assert.equal(command, "simulator_session_status");
    return null;
  });
  assert.equal(element("session").hidden, true);
});

test("starts the selected pack and confirms ending the exact open test session", async () => {
  const calls = [];
  const selected = { selected_pack_title: "<b>Gói thử</b>", session_id: null };
  const { window, element } = await runWindow(async (command, params) => {
    calls.push(command);
    if (command === "start_simulator_session") return { ...selected, session_id: "test-session" };
    if (command === "abort_simulator_session") assert.deepEqual(params, { sessionId: "test-session" });
    return selected;
  });
  assert.equal(element("session").hidden, false);
  assert.equal(element("status").textContent, "Sẵn sàng thử với <b>Gói thử</b>.");
  assert.equal(element("start").hidden, false);
  await element("start").listeners.get("click")();
  assert.equal(element("start").hidden, true);
  assert.equal(element("abort").hidden, false);
  window.confirm = () => false;
  await element("abort").listeners.get("click")();
  assert.deepEqual(calls, ["simulator_session_status", "start_simulator_session"]);
  window.confirm = () => true;
  await element("abort").listeners.get("click")();
  assert.equal(element("start").hidden, false);
  assert.equal(element("abort").hidden, true);
  assert.deepEqual(calls, ["simulator_session_status", "start_simulator_session", "abort_simulator_session"]);
});
