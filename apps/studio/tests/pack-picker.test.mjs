import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

const script = readFileSync(new URL("../shell/pack-picker.js", import.meta.url));
let sequence = 0;

const pack = (id, title, extra = {}) => ({ package_id: id, version: "1.0.0", title, is_deprecated: false, ...extra });
const page = (extra = {}) => ({ packs: [], selected: null, next_after: null, ...extra });

async function runWindow(invoke) {
  const control = () => ({ hidden: false, disabled: false, addEventListener(_event, callback) { this.click = callback; } });
  const choose = control();
  const elements = {
    "#pack-picker": { ...control(), querySelector: () => choose },
    "#installed-packs": { value: "", children: [], replaceChildren() { this.children = []; }, append(option) { this.children.push(option); } },
    "#pack-selection": { textContent: "", dataset: {} },
    "#pack-feedback": { textContent: "", hidden: true },
    "#pack-refresh": control(),
    "#pack-next": control(),
  };
  globalThis.document = { querySelector: (selector) => elements[selector], createElement: () => ({}) };
  const window = new EventTarget();
  window.__TAURI__ = { core: { invoke } };
  globalThis.window = window;
  await import(`data:text/javascript;base64,${script.toString("base64")}#${sequence++}`);
  const submit = () => elements["#pack-picker"].click({ preventDefault() {} });
  return { element: (selector) => elements[selector], choose, submit };
}

test("lists downloaded packs and marks the one in use", async () => {
  const household = pack("p-1", "Đồ vật trong nhà");
  const { element } = await runWindow(async () => page({ packs: [household, pack("p-2", "Động từ", { is_deprecated: true })], selected: household, next_after: "p-2" }));
  assert.deepEqual(element("#installed-packs").children.map((option) => [option.textContent, option.selected]),
    [["Đồ vật trong nhà · v1.0.0", true], ["Động từ · v1.0.0 · Bản cũ", false]]);
  assert.equal(element("#pack-selection").textContent, "Đã chọn Đồ vật trong nhà · v1.0.0");
  assert.equal(element("#pack-selection").dataset.tone, "good");
  assert.equal(element("#pack-next").hidden, false);
});

test("choosing is the next step only until a pack is chosen", async () => {
  const household = pack("p-1", "Đồ vật trong nhà");
  const { choose, submit } = await runWindow(async (command) => (
    command === "pack_picker_page" ? page({ packs: [household] }) : household));
  assert.equal(choose.className, "primary");
  await submit();
  assert.equal(choose.className, "");
});

test("says what is missing before a pack is chosen", async () => {
  const empty = await runWindow(async () => page());
  assert.equal(empty.element("#pack-picker").hidden, true);
  assert.match(empty.element("#pack-selection").textContent, /Chưa có bộ câu hỏi đã tải/);
  assert.equal(empty.element("#pack-selection").dataset.tone, "wait");

  const unread = await runWindow(async () => { throw new Error("boom"); });
  assert.match(unread.element("#pack-selection").textContent, /Không thể đọc/);
  assert.equal(unread.element("#pack-selection").dataset.tone, "bad");
});

test("choosing a pack updates the status, and a refusal keeps the old choice", async () => {
  const [first, second] = [pack("p-1", "Đồ vật trong nhà"), pack("p-2", "Động từ")];
  let refusal = null;
  const { element, submit } = await runWindow(async (command, { packageId } = {}) => {
    if (command === "pack_picker_page") return page({ packs: [first, second], selected: first });
    if (refusal) throw refusal;
    return packageId === "p-2" ? second : first;
  });
  element("#installed-packs").value = "p-2";
  await submit();
  assert.equal(element("#pack-selection").textContent, "Đã chọn Động từ · v1.0.0");
  assert.equal(element("#pack-selection").dataset.tone, "good");
  refusal = "pack_unavailable";
  await submit();
  assert.equal(element("#pack-feedback").hidden, false);
  assert.match(element("#pack-feedback").textContent, /hiện không thể dùng/);
  assert.equal(element("#pack-selection").textContent, "Đã chọn Đồ vật trong nhà · v1.0.0");
});
