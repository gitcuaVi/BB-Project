import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

const script = readFileSync(new URL("../shell/simulator-session.js", import.meta.url));
let sequence = 0;

async function runWindow(invoke) {
  const elements = new Map(["session", "status", "feedback", "start", "abort", "round", "answer", "run"].map((id) => [id, {
    hidden: true,
    dataset: {},
    listeners: new Map(),
    addEventListener(event, callback) { this.listeners.set(event, callback); },
  }]));
  const window = new EventTarget();
  window.__TAURI__ = { core: { invoke } };
  window.askConfirmation = async () => true;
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
  assert.equal(element("status").dataset.tone, "wait");
  assert.equal(element("start").hidden, false);
  assert.equal(element("round").hidden, true);
  await element("start").listeners.get("click")();
  assert.equal(element("status").dataset.tone, "good");
  assert.equal(element("start").hidden, true);
  assert.equal(element("abort").hidden, false);
  assert.equal(element("round").hidden, false);
  window.askConfirmation = async () => false;
  await element("abort").listeners.get("click")();
  assert.deepEqual(calls, ["simulator_session_status", "start_simulator_session"]);
  window.askConfirmation = async () => true;
  await element("abort").listeners.get("click")();
  assert.equal(element("start").hidden, false);
  assert.equal(element("abort").hidden, true);
  assert.deepEqual(calls, ["simulator_session_status", "start_simulator_session", "abort_simulator_session"]);
});

test("submits one round for the displayed session and renders the Engine counts", async () => {
  const calls = [];
  let finishRound;
  const { element } = await runWindow(async (command, params) => {
    calls.push(command);
    if (command === "simulator_session_status") {
      return { selected_pack_title: "Gói thử", session_id: "test-session" };
    }
    assert.equal(command, "run_simulator_round");
    assert.deepEqual(params, { sessionId: "test-session", answer: " lighter " });
    return new Promise((resolve) => { finishRound = resolve; });
  });
  const submit = () => element("round").listeners.get("submit")({ preventDefault() {} });
  element("answer").value = " ";
  await submit();
  assert.equal(element("feedback").textContent, "Nhập câu trả lời từ 1 đến 500 ký tự.");
  assert.equal(element("feedback").dataset.tone, "bad");
  element("answer").value = " lighter ";
  const pending = submit();
  assert.equal(element("run").disabled, true);
  assert.equal(element("feedback").textContent, "Đang chạy vòng thử…");
  assert.equal(element("feedback").dataset.tone, "wait");
  await submit();
  assert.deepEqual(calls, ["simulator_session_status", "run_simulator_round"]);
  finishRound({ accepted_comments: 1, correct_viewers: 1, ignored_duplicate: true });
  await pending;
  assert.equal(element("run").disabled, false);
  assert.equal(element("feedback").textContent,
    "Đã nhận 1 câu trả lời. Có 1 người trả lời đúng. Đã bỏ qua event lặp.");
  assert.equal(element("feedback").dataset.tone, "good");
});

test("a refresh caused by coming back to the window does not swallow the confirmed action", async () => {
  const calls = [];
  const open = { selected_pack_title: "Gói thử", session_id: "test-session" };
  let finishRefresh;
  const { window, element } = await runWindow(async (command) => {
    calls.push(command);
    if (command === "abort_simulator_session") return { ...open, session_id: null };
    return calls.length === 1 ? open : new Promise((resolve) => { finishRefresh = resolve; });
  });
  // The operator may look at another window while the question is open.
  window.askConfirmation = async () => {
    window.dispatchEvent(new Event("focus"));
    return true;
  };
  await element("abort").listeners.get("click")();
  assert.deepEqual(calls, ["simulator_session_status", "simulator_session_status", "abort_simulator_session"]);
  assert.equal(element("abort").hidden, true);
  finishRefresh(open);
  await new Promise((resolve) => { setImmediate(resolve); });
  assert.equal(element("abort").hidden, true, "a status read before the action must not overwrite its result");
});
