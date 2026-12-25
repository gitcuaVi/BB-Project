import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

const script = readFileSync(new URL("../shell/views.js", import.meta.url));
let sequence = 0;

/** Two screens with one heading each, a status line below the first, a second panel on the settings screen and one link per screen. */
async function openWindow(hash = "") {
  const views = { live: { hidden: false }, settings: { hidden: true } };
  const moves = [];
  const target = (id, view, heading = id) => [id, {
    attributes: new Map(),
    hasAttribute(name) { return this.attributes.has(name); },
    setAttribute(name, value) { this.attributes.set(name, value); },
    closest: (selector) => (selector === ".view" || view === null ? view : { querySelector: () => elements.get(heading) }),
    focus: (options) => moves.push(["focus", id, options]),
    scrollIntoView: () => moves.push(["scroll", id]),
  }];
  const elements = new Map([target("round", views.live), target("round-status", views.live, "round"), target("settings", views.settings),
    target("secrets", views.settings), target("outside", null)]);
  const links = ["#round", "#settings"].map((href) => ({
    hash: href,
    attributes: {},
    setAttribute(name, value) { this.attributes[name] = value; },
    removeAttribute(name) { delete this.attributes[name]; },
  }));
  let changed;
  globalThis.document = {
    getElementById: (id) => elements.get(id) ?? null,
    querySelectorAll: (selector) => (selector === ".view" ? Object.values(views) : links),
  };
  globalThis.window = {
    location: { hash },
    addEventListener: (type, callback) => { assert.equal(type, "hashchange"); changed = callback; },
  };
  await import(`data:text/javascript;base64,${script.toString("base64")}#${sequence++}`);
  return {
    views, moves, elements,
    current: () => links.filter((link) => link.attributes["aria-current"] === "page").map((link) => link.hash),
    go(next) { globalThis.window.location.hash = next; changed(); },
  };
}

test("starts on the first screen without moving focus", async () => {
  const { views, moves, current } = await openWindow();
  assert.deepEqual([views.live.hidden, views.settings.hidden], [false, true]);
  assert.deepEqual(current(), ["#round"]);
  assert.deepEqual(moves, []);
});

test("a link to any panel opens the screen that holds it and lands on the panel", async () => {
  const { views, moves, current, elements, go } = await openWindow();
  go("#secrets");
  assert.deepEqual([views.live.hidden, views.settings.hidden], [true, false]);
  assert.deepEqual(current(), ["#settings"]);
  // Headings cannot take focus by themselves.
  assert.equal(elements.get("secrets").attributes.get("tabindex"), "-1");
  assert.deepEqual(moves, [["focus", "secrets", { preventScroll: true }], ["scroll", "secrets"]]);
});

test("a status line takes the focus with its panel shown from the heading", async () => {
  const { moves, go } = await openWindow("#settings");
  go("#round-status");
  assert.deepEqual(moves, [["focus", "round-status", { preventScroll: true }], ["scroll", "round"]]);
});

test("the Back key returns to the first screen", async () => {
  const { views, current, go } = await openWindow("#settings");
  assert.deepEqual([views.live.hidden, views.settings.hidden], [true, false]);
  go("");
  assert.deepEqual([views.live.hidden, views.settings.hidden], [false, true]);
  assert.deepEqual(current(), ["#round"]);
});

test("an address that names nothing on a screen never leaves the window empty", async () => {
  const { views, go } = await openWindow("#missing");
  assert.deepEqual([views.live.hidden, views.settings.hidden], [false, true]);
  go("#outside");
  assert.deepEqual([views.live.hidden, views.settings.hidden], [false, true]);
});
