import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

const script = readFileSync(new URL("../shell/secrets.js", import.meta.url));
let sequence = 0;
const KEY = "sk-proj-abcdefghijklmnopqrstuvwxyz0123456789";
const state = (is_configured) => [{ kind: "openai_api_key", is_configured }];

async function runWindow(invoke) {
  const elements = new Map(["status", "form", "value", "save", "revoke", "feedback"].map((id) => [id, {
    hidden: true,
    disabled: false,
    value: "",
    textContent: "",
    dataset: {},
    listeners: new Map(),
    addEventListener(event, callback) { this.listeners.set(event, callback); },
  }]));
  const selectors = { "#secret-openai-status": "status", "#secret-openai-form": "form",
    "#secret-openai-value": "value", "#secret-openai-save": "save",
    "#secret-openai-revoke": "revoke", "#secret-feedback": "feedback" };
  globalThis.document = { querySelector: (selector) => elements.get(selectors[selector]) };
  const window = { __TAURI__: { core: { invoke } }, askConfirmation: async () => true };
  globalThis.window = window;
  await import(`data:text/javascript;base64,${script.toString("base64")}#${sequence++}`);
  const element = (id) => elements.get(id);
  const submit = () => element("form").listeners.get("submit")({ preventDefault() {} });
  return { window, element, submit };
}

test("saves once, clears the input immediately and never shows the key again", async () => {
  const calls = [];
  let finish;
  const { element, submit } = await runWindow(async (command, args) => {
    calls.push([command, args]);
    if (command === "secret_status") return state(false);
    return new Promise((resolve) => { finish = resolve; });
  });
  assert.equal(element("status").textContent, "Chưa cấu hình khóa OpenAI.");
  assert.equal(element("status").dataset.tone, "idle");
  assert.deepEqual([element("revoke").disabled, element("revoke").hidden], [true, true]);
  element("value").value = KEY;
  const pending = submit();
  assert.equal(element("value").value, "");
  await submit();
  assert.deepEqual(calls.slice(1), [["save_secret", { kind: "openai_api_key", value: KEY }]]);
  finish(state(true));
  await pending;
  assert.equal(element("status").textContent, "Đã cấu hình khóa OpenAI.");
  assert.equal(element("status").dataset.tone, "good");
  assert.equal(element("save").textContent, "Thay khóa");
  assert.deepEqual([element("revoke").disabled, element("revoke").hidden], [false, false]);
  assert.ok(!JSON.stringify([...Object.values(element("status")), element("feedback").textContent]).includes(KEY));
});

test("reports a rejected key without echoing it", async () => {
  const { element, submit } = await runWindow(async (command) => {
    if (command === "secret_status") return state(false);
    throw "secret_invalid";
  });
  element("value").value = "nope";
  await submit();
  assert.equal(element("feedback").hidden, false);
  assert.match(element("feedback").textContent, /không đúng định dạng/);
  assert.equal(element("value").value, "");
  assert.ok(!element("feedback").textContent.includes("nope"));
});

test("revoke needs confirmation and runs once", async () => {
  const calls = [];
  const { window, element } = await runWindow(async (command) => {
    calls.push(command);
    return command === "revoke_secret" ? state(false) : state(true);
  });
  assert.equal(element("revoke").disabled, false);
  window.askConfirmation = async () => false;
  await element("revoke").listeners.get("click")();
  assert.deepEqual(calls, ["secret_status"]);
  window.askConfirmation = async () => true;
  await element("revoke").listeners.get("click")();
  assert.deepEqual(calls, ["secret_status", "revoke_secret"]);
  assert.equal(element("status").textContent, "Chưa cấu hình khóa OpenAI.");
  assert.deepEqual([element("revoke").disabled, element("revoke").hidden], [true, true]);
});

test("a malformed status leaves revoke disabled and shows a safe error", async () => {
  const { element } = await runWindow(async () => [{ kind: "other", is_configured: true }]);
  assert.equal(element("revoke").disabled, true);
  assert.equal(element("feedback").hidden, false);
});
