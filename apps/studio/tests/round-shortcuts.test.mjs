import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

const script = readFileSync(new URL("../shell/round-shortcuts.js", import.meta.url));
const html = readFileSync(new URL("../shell/index.html", import.meta.url), "utf8");
let sequence = 0;

async function openWindow({ isControlScreenOpen = true } = {}) {
  const pressed = [];
  const elements = new Map([["#live-view", { hidden: !isControlScreenOpen }]]);
  const window = { location: { hash: "" } };
  const watched = new Map();
  let listener;
  globalThis.window = window;
  globalThis.MutationObserver = class {
    constructor(callback) { this.callback = callback; }
    observe(element) { watched.set(element, this.callback); }
    disconnect() { watched.clear(); }
  };
  globalThis.document = {
    addEventListener: (_type, callback) => { listener = callback; },
    querySelector(selector) {
      if (!elements.has(selector)) {
        elements.set(selector, { disabled: false, hidden: true, textContent: selector, click: () => pressed.push(selector),
          scrolls: 0, scrollIntoView() { this.scrolls += 1; } });
      }
      return elements.get(selector);
    },
  };
  await import(`data:text/javascript;base64,${script.toString("base64")}#${sequence++}`);
  const press = (code, extra = {}) => {
    const event = { code, ctrlKey: true, altKey: false, shiftKey: false, metaKey: false, repeat: false, wasPrevented: false,
      preventDefault() { this.wasPrevented = true; }, ...extra };
    listener(event);
    return event.wasPrevented;
  };
  const element = (selector) => elements.get(selector);
  const setDisabled = (selector, disabled) => {
    element(selector).disabled = disabled;
    watched.get(element(selector))?.();
  };
  return { window, press, pressed, element, setDisabled };
}

test("each shortcut presses the button that advertises it", async () => {
  const { press, pressed } = await openWindow();
  const advertised = [...html.matchAll(/<button id="([^"]+)"[^>]*aria-keyshortcuts="Control\+(\w)" data-shortcut="Ctrl\+(\w)"/g)];
  assert.equal(advertised.length, 7);
  for (const [, id, key, shown] of advertised) {
    assert.equal(key, shown);
    assert.equal(press(/\d/.test(key) ? `Digit${key}` : `Key${key}`), true);
    assert.equal(pressed.at(-1), `#${id}`);
  }
  press("Numpad2");
  assert.equal(pressed.at(-1), "#round-control-start");
});

test("ignores typing, AltGr and held keys", async () => {
  const { press, pressed } = await openWindow();
  assert.equal(press("Digit2", { ctrlKey: false }), false);
  assert.equal(press("Digit2", { altKey: true }), false);
  assert.equal(press("KeyC"), false);
  assert.equal(press("Digit2", { repeat: true }), true);
  assert.deepEqual(pressed, []);
});

test("does nothing while a question waits for an answer", async () => {
  const { press, pressed, element } = await openWindow();
  element("#confirmation").open = true;
  assert.equal(press("Digit2"), true);
  assert.deepEqual(pressed, []);
  element("#confirmation").open = false;
  press("Digit2");
  assert.deepEqual(pressed, ["#round-control-start"]);
});

test("brings up the control screen, where the result of the key shows", async () => {
  const open = await openWindow();
  open.press("Digit2");
  assert.equal(open.window.location.hash, "");

  const elsewhere = await openWindow({ isControlScreenOpen: false });
  elsewhere.press("KeyC");
  assert.equal(elsewhere.window.location.hash, "");
  elsewhere.press("Digit2");
  assert.equal(elsewhere.window.location.hash, "#round-control-status");
  assert.deepEqual(elsewhere.pressed, ["#round-control-start"]);
});

test("an unavailable action is explained instead of pressed", async () => {
  const { press, pressed, element } = await openWindow();
  Object.assign(element("#round-control-start"), { disabled: true, textContent: "Bắt đầu vòng" });
  press("Digit2");
  assert.deepEqual(pressed, []);
  assert.equal(element("#round-control-feedback").textContent, "Chưa thể dùng: Bắt đầu vòng.");
  assert.equal(element("#round-control-feedback").hidden, false);
  assert.equal(element("#round-control-feedback").scrolls, 1);
});

test("the explanation goes once its key lights up, a newer answer stays", async () => {
  const { press, element, setDisabled } = await openWindow();
  const feedback = element("#round-control-feedback");
  setDisabled("#round-control-start", true);
  setDisabled("#round-control-close", true);
  press("Digit2");
  setDisabled("#round-control-close", false);
  setDisabled("#round-control-start", true);
  assert.equal(feedback.hidden, false);
  setDisabled("#round-control-start", false);
  assert.equal(feedback.hidden, true);

  setDisabled("#round-control-start", true);
  press("Digit2");
  feedback.textContent = "Phiên này đã hết câu hỏi.";
  setDisabled("#round-control-start", false);
  assert.equal(feedback.hidden, false);
});
