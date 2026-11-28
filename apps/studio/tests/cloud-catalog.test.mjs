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

  addEventListener(event, handler) { this.#handlers.set(event, handler); }
  replaceChildren() { this.children = []; }
  append(element) { this.children.push(element); }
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
    createElement: () => new Element(),
  };
  await import(`data:text/javascript;base64,${script.toString("base64")}#test-${moduleNumber++}`);
  return { control: (name) => controls.get(name), events };
}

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
  assert.equal(control("packs").children[0].textContent, "<b>fixture</b> · v1.2.0 · Đã tải · Bản cũ · Cần cập nhật Studio");
  assert.equal(control("packs").children[0].children.length, 0);
  assert.equal(control("next").hidden, false);
  await control("next").click();
  assert.equal(control("packs").children[0].textContent, "<b>fixture</b> · v2.0.0");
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
  const download = control("packs").children[0].children[0];
  await download.click();
  assert.match(control("feedback").textContent, /Bấm tải lại/);
  assert.equal(download.disabled, false);
  assert.equal(updates, 0);
  await download.click();
  assert.equal(updates, 1);
  assert.equal(control("packs").children[0].children.length, 0);
  assert.match(control("packs").children[0].textContent, /Đã tải/);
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
  await control("sync").click();
  assert.equal(syncAttempts, 12);
  assert.equal(updates, 2);
  assert.equal(activationChanges, 1);
  assert.equal(control("packs").hidden, false);
  assert.equal(control("feedback").textContent, "Hãy lấy mã mới để kích hoạt lại thiết bị.");
});
