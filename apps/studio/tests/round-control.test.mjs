import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

const script = readFileSync(new URL("../shell/round-control.js", import.meta.url));
let sequence = 0;

const noStandings = { participants_count: 0, ranked_participants_count: 0, top: [] };

const quietVoice = { available: true, is_muted: false, mute_revision: 0 };

function view(round_state, round_sequence, actions, needs_recovery = false, standings = noStandings,
  voice = quietVoice) {
  return {
    cursor: { session_id: "session-1", session_revision: 1, round_sequence },
    session_state: "active",
    round_state, actions, needs_recovery, standings, voice,
  };
}

async function runWindow(invoke) {
  const ids = ["status", "feedback", "counts", "leaderboard", "prepare", "start", "close", "skip",
    "replay_voice", "cancel_voice", "mute"];
  const elements = new Map(ids.map((id) => [id, {
    hidden: true,
    children: [],
    attributes: {},
    setAttribute(name, value) { this.attributes[name] = value; },
    addEventListener(_event, callback) { this.click = callback; },
    replaceChildren(...children) { this.children = children; },
  }]));
  const document = new EventTarget();
  document.hidden = false;
  document.createElement = () => ({});
  document.querySelector = (selector) => elements.get(selector.slice("#round-control-".length));
  const window = {
    __TAURI__: { core: { invoke } },
    confirm: async () => true,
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
  window.confirm = async () => false;
  await element("skip").click();
  assert.equal(calls.length, 1);
});

test("renders participants, correct count and leaderboard as inert text", async () => {
  const standings = {
    participants_count: 5,
    ranked_participants_count: 2,
    top: [
      { rank: 1, display_name: "<b>Lan</b>", total_score: 300, correct_answers_count: 3 },
      { rank: 2, display_name: "Minh", total_score: 100, correct_answers_count: 1 },
    ],
  };
  let current = view("showing_result", 3, ["prepare"], false, standings);
  const { window, element } = await runWindow(async () => current);
  assert.equal(element("counts").textContent, "Người tham gia: 5 · Có câu đúng: 2");
  const rows = element("leaderboard").children;
  assert.deepEqual(rows.map((row) => row.value), [1, 2]);
  assert.equal(rows[0].textContent, "<b>Lan</b> — 300 điểm, 3 câu đúng");
  current = view("idle", 4, ["prepare"]);
  await window.refresh();
  assert.equal(element("leaderboard").children.length, 0);
  current = { ...current, standings: { ...standings, top: [{ rank: 0.5 }] } };
  await window.refresh();
  assert.match(element("status").textContent, /Không thể đọc/);
  assert.equal(element("counts").textContent, "");
});

test("offers voice replay and cancel only when Engine lists them and sends the shown cursor", async () => {
  const finished = view("showing_result", 5, ["prepare", "replay_voice"]);
  const calls = [];
  const { element } = await runWindow(async (command, args) => {
    if (command === "round_control_status") return finished;
    calls.push([command, args]);
    return view("announcing", 6, ["cancel_voice"]);
  });
  assert.equal(element("replay_voice").disabled, false);
  assert.equal(element("cancel_voice").disabled, true);
  await element("replay_voice").click();
  assert.deepEqual(calls, [["apply_round_control", { cursor: finished.cursor, action: "replay_voice" }]]);
  assert.equal(element("replay_voice").disabled, true);
  assert.equal(element("cancel_voice").disabled, false);
});

test("emergency stop sends the shown mute revision once and unmutes from fresh state", async () => {
  const calls = [];
  let finish;
  const { element } = await runWindow(async (command, args) => {
    if (command === "round_control_status") {
      return view("announcing", 2, ["cancel_voice"], false, noStandings, quietVoice);
    }
    calls.push([command, args]);
    return new Promise((resolve) => { finish = resolve; });
  });
  assert.equal(element("mute").disabled, false);
  assert.equal(element("mute").attributes["aria-pressed"], "false");
  const pending = element("mute").click();
  await element("mute").click();
  assert.equal(element("mute").disabled, true);
  assert.deepEqual(calls, [["set_voice_mute", { expectedRevision: 0, isMuted: true }]]);
  finish(view("showing_result", 3, ["prepare"], false, noStandings,
    { available: true, is_muted: true, mute_revision: 1 }));
  await pending;
  assert.equal(element("mute").attributes["aria-pressed"], "true");
  assert.match(element("mute").textContent, /Bật lại/);
  assert.match(element("status").textContent, /Giọng đọc đang bị dừng/);
  assert.equal(element("replay_voice").disabled, true);
});

test("mute control stays disabled without a voice runtime and rejects malformed voice state", async () => {
  let current = view("idle", 0, ["prepare"], false, noStandings,
    { available: false, is_muted: false, mute_revision: 0 });
  const { window, element } = await runWindow(async () => current);
  assert.equal(element("mute").disabled, true);
  current = view("idle", 0, ["prepare"], false, noStandings, { available: true, is_muted: "no" });
  await window.refresh();
  assert.match(element("status").textContent, /Không thể đọc/);
  assert.equal(element("mute").disabled, true);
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

test("keyboard focus stays on the round controls without moving to another action", async () => {
  let current = view("idle", 0, ["prepare"]);
  const { element } = await runWindow(async (command) => {
    if (command === "apply_round_control") current = view("preparing", 1, ["start"]);
    if (command === "set_voice_mute") current = { ...current, voice: { ...quietVoice, is_muted: true, mute_revision: 1 } };
    return current;
  });
  const focused = [];
  for (const id of ["status", "prepare", "start", "mute"]) element(id).focus = () => focused.push(id);

  document.activeElement = element("prepare");
  const preparing = element("prepare").click();
  document.activeElement = {};
  await preparing;
  assert.deepEqual(focused, ["status"]);

  document.activeElement = element("mute");
  const muting = element("mute").click();
  document.activeElement = {};
  await muting;
  assert.deepEqual(focused, ["status", "mute"]);
});

test("polling keeps an unchanged leaderboard in place", async () => {
  const standings = { participants_count: 1, ranked_participants_count: 1,
    top: [{ rank: 1, display_name: "Lan", total_score: 100, correct_answers_count: 1 }] };
  let current = view("showing_result", 1, ["prepare"], false, standings);
  const { window, element } = await runWindow(async () => structuredClone(current));
  const row = element("leaderboard").children[0];
  await window.refresh();
  assert.equal(element("leaderboard").children[0], row);
  current = view("showing_result", 1, ["prepare"], false, { ...standings, top: [{ ...standings.top[0], total_score: 200 }] });
  await window.refresh();
  assert.match(element("leaderboard").children[0].textContent, /200 điểm/);
});
