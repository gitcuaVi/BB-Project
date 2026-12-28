import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { test } from "node:test";

const shell = new URL("../shell/", import.meta.url);
const capabilities = new URL("../src-tauri/capabilities/", import.meta.url);
const read = (name) => readFileSync(new URL(name, shell), "utf8");
const scripts = readdirSync(shell).filter((name) => name.endsWith(".js"));
let sequence = 0;

const button = () => {
  const listeners = [];
  return { textContent: "", addEventListener: (_type, listener) => { listeners.push(listener); }, press: () => { for (const listener of listeners) listener(); } };
};

/** A dialog that closes like the browser's: the value stays unless a new one is given. */
async function openWindow() {
  let onClose = [];
  const dialog = {
    open: false,
    returnValue: "",
    addEventListener: (type, listener) => { assert.equal(type, "close"); onClose.push(listener); },
    showModal() { this.open = true; },
    close(value) {
      if (value !== undefined) this.returnValue = value;
      this.open = false;
      const listeners = onClose;
      onClose = [];
      for (const listener of listeners) listener();
    },
  };
  const elements = { "#confirmation": dialog, "#confirmation-question": {}, "#confirmation-consequence": {}, "#confirmation-keep": button(), "#confirmation-proceed": button() };
  globalThis.window = {};
  globalThis.document = { querySelector: (selector) => elements[selector] };
  await import(`data:text/javascript;base64,${Buffer.from(read("confirmation.js")).toString("base64")}#${sequence++}`);
  return { ask: globalThis.window.askConfirmation, dialog, keep: elements["#confirmation-keep"], proceed: elements["#confirmation-proceed"], elements };
}

const request = { question: "Bỏ qua vòng?", consequence: "Mất câu trả lời.", action: "Bỏ qua" };

test("says what is lost and names the action on its button", async () => {
  const { ask, elements, proceed, dialog } = await openWindow();
  const answer = ask(request);
  assert.equal(dialog.open, true);
  assert.equal(elements["#confirmation-question"].textContent, request.question);
  assert.equal(elements["#confirmation-consequence"].textContent, request.consequence);
  assert.equal(proceed.textContent, request.action);
  proceed.press();
  assert.equal(await answer, true);
});

test("going back and Escape keep things as they are, also after an earlier yes", async () => {
  const { ask, dialog, keep, proceed } = await openWindow();
  const agreed = ask(request);
  proceed.press();
  assert.equal(await agreed, true);
  const kept = ask(request);
  keep.press();
  assert.equal(await kept, false);
  const escaped = ask(request);
  dialog.close();
  assert.equal(await escaped, false);
});

test("a second question does not replace the one on screen", async () => {
  const { ask, elements, proceed } = await openWindow();
  const first = ask(request);
  assert.equal(await ask({ ...request, question: "Câu khác?" }), false);
  assert.equal(elements["#confirmation-question"].textContent, request.question);
  proceed.press();
  assert.equal(await first, true);
});

test("the safe button has the focus when the question opens", () => {
  assert.match(read("index.html"), /<button id="confirmation-keep"[^>]*\sautofocus>/);
});

// Without the await the Promise is always truthy and the action runs without an answer.
test("every confirmation waits for the answer", () => {
  const calls = scripts.filter((name) => name !== "confirmation.js").flatMap((name) => (
    [...read(name).matchAll(/(.{0,8})window\.askConfirmation\(\{([\s\S]*?)\}\)(.{0,11})/g)].map(([, before, body, after]) => ({ name, before, body, after }))
  ));
  assert.equal(calls.length, 5);
  assert.deepEqual(calls.filter(({ before, after }) => !before.endsWith("(await ") || !after.startsWith(") !== true")), []);
  assert.deepEqual(calls.filter(({ body }) => !["question", "consequence", "action"].every((part) => body.includes(`${part}: "`))), []);
});

// tauri-plugin-dialog turns these into a call the window has no permission for: they would seem to
// say yes without ever showing anything.
test("no script uses the dialogs of the browser and the window has no permission for them", () => {
  assert.deepEqual(scripts.filter((name) => /\b(?:window\.)?(?:confirm|alert|prompt)\(/.test(read(name))), []);
  const permissions = readdirSync(capabilities).flatMap((name) => JSON.parse(readFileSync(new URL(name, capabilities), "utf8")).permissions);
  assert.deepEqual(permissions.filter((permission) => String(permission).startsWith("dialog:")), []);
});
