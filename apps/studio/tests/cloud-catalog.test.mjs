import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

const script = readFileSync(new URL("../shell/cloud-catalog.js", import.meta.url));
let moduleNumber = 0;

class Element {
  #handlers = new Map();
  children = [];
  hidden = false;
  textContent = "";
  disabled = false;
  dataset = {};

  addEventListener(event, handler) { this.#handlers.set(event, handler); }
  replaceChildren(...elements) { this.children = elements; }
  append(...elements) { this.children.push(...elements); }
  setAttribute() {}
  click() { return this.#handlers.get("click")(); }
}

async function runWindow(invoke) {
  const controls = new Map(["packs", "status", "feedback", "sync", "first", "next"]
    .map((name) => [name, new Element()]));
  const events = new EventTarget();
  events.__TAURI__ = { core: { invoke } };
  globalThis.window = events;
  globalThis.document = {
    querySelector: (selector) => controls.get(selector.slice("#catalog-".length)),
    createElement: (tag) => Object.assign(new Element(), { tag }),
  };
  await import(`data:text/javascript;base64,${script.toString("base64")}#test-${moduleNumber++}`);
  return { control: (name) => controls.get(name), events };
}

const textOf = (element) => (element.children.length === 0 ? element.textContent : element.children.map(textOf).join(" | "));
const rowText = (control) => textOf(control("packs").children[0]);
const downloadIn = (control) => control("packs").children[0].children.find(({ tag }) => tag === "button");

function pack(overrides = {}) {
  return {
    package_id: "fixture-pack-1",
    game_pack_id: "<b>fixture</b>",
    game_pack_version: "1.2.0",
    is_installed: true,
    is_deprecated: true,
    requires_studio_update: true,
    ...overrides,
  };
}

test("renders pack metadata as text and navigates cached pages", async () => {
  const cursors = [];
  const { control } = await runWindow(async (command, { after }) => {
    assert.equal(command, "cloud_catalog_page");
    cursors.push(after);
    return after === null ? { packs: [pack()], next_after: "fixture-pack-1" }
      : { packs: [pack({ game_pack_version: "2.0.0", is_installed: false, is_deprecated: false, requires_studio_update: false })], next_after: null };
  });
  assert.equal(rowText(control), "<b>fixture</b> | Phiên bản 1.2.0 · Bản cũ | Đã tải | Cần cập nhật Studio");
  assert.equal(downloadIn(control), undefined);
  assert.equal(control("next").hidden, false);
  // An answer about a pack does not follow to a page without that pack.
  control("feedback").hidden = false;
  await control("next").click();
  assert.equal(control("feedback").hidden, true);
  assert.equal(rowText(control), "<b>fixture</b> | Phiên bản 2.0.0 | Tải gói");
  assert.equal(control("next").hidden, true);
  assert.equal(control("first").hidden, false);
  await control("first").click();
  assert.deepEqual(cursors, [null, "fixture-pack-1", null]);
});

test("retries an interrupted install and refreshes both lists after the native receipt", async () => {
  let attempts = 0;
  let updates = 0;
  let installed = false;
  const { control, events } = await runWindow(async (command, params) => {
    if (command === "cloud_catalog_page") return {
      packs: [pack({ is_installed: installed, requires_studio_update: false })], next_after: null,
    };
    assert.equal(command, "install_cloud_pack");
    assert.deepEqual(params, { packageId: "fixture-pack-1" });
    attempts += 1;
    assert.equal(control("sync").disabled, true);
    if (attempts === 1) throw { code: "package_download_failed" };
    installed = true;
    return { cleanup_pending: false };
  });
  events.addEventListener("studio-packs-updated", () => { updates += 1; });
  const download = downloadIn(control);
  await download.click();
  assert.match(control("feedback").textContent, /Bấm tải lại/);
  assert.equal(control("feedback").dataset.tone, "bad");
  assert.equal(download.disabled, false);
  assert.equal(updates, 0);
  await download.click();
  assert.equal(updates, 1);
  assert.equal(control("feedback").dataset.tone, "good");
  assert.equal(downloadIn(control), undefined);
  assert.match(rowText(control), /Đã tải/);
});

test("marks what is on this machine and what this Studio is too old for", async () => {
  const { control } = await runWindow(async () => ({ next_after: null, packs: [
    pack({ is_deprecated: false, requires_studio_update: false }),
    pack({ is_installed: false, is_deprecated: false }),
  ] }));
  const marks = control("packs").children.map((row) => row.children.filter(({ dataset }) => dataset.tone).map(({ textContent, dataset }) => [textContent, dataset.tone]));
  assert.deepEqual(marks, [[["Đã tải", "good"]], [["Cần cập nhật Studio", "wait"]]]);
});

test("syncing is the next step only while there is nothing to pick from", async () => {
  let packs = [];
  const { control } = await runWindow(async (command) => (
    command === "cloud_catalog_page" ? { packs, next_after: null } : { has_more: false, changed_count: 1 }));
  assert.equal(control("sync").className, "primary");
  packs = [pack()];
  await control("sync").click();
  assert.equal(control("sync").className, "");
});

test("sync respects batch size and leaves the cached list visible after an interrupted batch", async () => {
  let syncAttempts = 0;
  let updates = 0;
  let activationChanges = 0;
  const { control, events } = await runWindow(async (command) => {
    if (command === "cloud_catalog_page") return { packs: [pack()], next_after: null };
    assert.equal(command, "sync_cloud_catalog_page");
    syncAttempts += 1;
    if (syncAttempts === 12) throw { code: "refresh_uncertain" };
    return { has_more: true, changed_count: 1 };
  });
  events.addEventListener("studio-packs-updated", () => { updates += 1; });
  events.addEventListener("studio-device-activation-changed", () => { activationChanges += 1; });
  await control("sync").click();
  assert.equal(syncAttempts, 10);
  assert.equal(control("sync").textContent, "Đồng bộ tiếp");
  assert.equal(control("feedback").dataset.tone, "wait");
  await control("sync").click();
  assert.equal(syncAttempts, 12);
  assert.equal(updates, 2);
  assert.equal(activationChanges, 1);
  assert.equal(control("packs").hidden, false);
  assert.equal(control("feedback").textContent, "Hãy lấy mã mới để kích hoạt lại thiết bị.");
});
