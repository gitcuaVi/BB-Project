import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

const script = readFileSync(new URL("../shell/round-shortcuts.js", import.meta.url));
const html = readFileSync(new URL("../shell/index.html", import.meta.url), "utf8");
let sequence = 0;

async function openWindow() {
  const pressed = [];
  const elements = new Map();
  let listener;
  globalThis.document = {
    addEventListener: (_type, callback) => { listener = callback; },
    querySelector(selector) {
      if (!elements.has(selector)) {
        elements.set(selector, { disabled: false, hidden: true, textContent: selector, click: () => pressed.push(selector) });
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
  return { press, pressed, element: (selector) => elements.get(selector) };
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

test("an unavailable action is explained instead of pressed", async () => {
  const { press, pressed, element } = await openWindow();
  Object.assign(element("#round-control-start"), { disabled: true, textContent: "Bắt đầu vòng" });
  press("Digit2");
  assert.deepEqual(pressed, []);
  assert.equal(element("#round-control-feedback").textContent, "Chưa thể dùng: Bắt đầu vòng.");
  assert.equal(element("#round-control-feedback").hidden, false);
});
