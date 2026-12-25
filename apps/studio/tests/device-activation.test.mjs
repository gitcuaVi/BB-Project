import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

const script = readFileSync(new URL("../shell/device-activation.js", import.meta.url));
let sequence = 0;

async function runWindow(invoke) {
  const submitButton = { disabled: false };
  const form = {
    hidden: true,
    querySelector: () => submitButton,
    addEventListener(_event, callback) { this.submit = () => callback({ preventDefault() {} }); },
  };
  const elements = {
    "#activation-form": form,
    "#activation-status": { textContent: "", dataset: {} },
    "#device-name": { value: "Máy live" },
    "#activation-code": { value: "" },
  };
  globalThis.document = { querySelector: (selector) => elements[selector] };
  globalThis.window = { __TAURI__: { core: { invoke } }, addEventListener: () => {} };
  await import(`data:text/javascript;base64,${script.toString("base64")}#${sequence++}`);
  return { form, submitButton, status: elements["#activation-status"], code: elements["#activation-code"] };
}

test("asks for a code only while the device still needs one", async () => {
  const states = [
    ["activated", true, "good", /đã lưu thông tin kích hoạt/],
    ["awaiting_code", false, "wait", /Lấy mã kích hoạt/],
    ["reactivation_required", false, "bad", /kích hoạt lại Studio/],
    ["something_new", true, "bad", /không thể kiểm tra/],
  ];
  for (const [state, isFormHidden, tone, text] of states) {
    const { form, status } = await runWindow(async () => state);
    assert.equal(form.hidden, isFormHidden, state);
    assert.equal(status.dataset.tone, tone, state);
    assert.match(status.textContent, text);
  }
});

test("a Studio built without a Cloud address is not reported as trouble", async () => {
  const { status } = await runWindow(async () => { throw { code: "cloud_unconfigured" }; });
  assert.match(status.textContent, /chưa được cấu hình địa chỉ Cloud/);
  assert.equal(status.dataset.tone, "idle");
});

test("sends the code once, clears the field and explains a refusal", async () => {
  const calls = [];
  let refusal = { code: "code_rejected" };
  const { form, status, code, submitButton } = await runWindow(async (command, args) => {
    if (command === "activation_state") return "awaiting_code";
    calls.push([command, args]);
    if (refusal) throw refusal;
    return undefined;
  });
  code.value = "ABCD-1234";
  await form.submit();
  assert.equal(code.value, "");
  assert.deepEqual(calls, [["activate_device", { activationCode: "ABCD-1234", deviceName: "Máy live" }]]);
  assert.match(status.textContent, /sai, đã dùng hoặc hết hạn/);
  assert.equal(status.dataset.tone, "bad");
  assert.equal(form.hidden, false);
  assert.equal(submitButton.disabled, false);
  refusal = null;
  await form.submit();
  assert.equal(form.hidden, true);
  assert.equal(status.dataset.tone, "good");
});

test("never echoes an error it does not know", async () => {
  const { status } = await runWindow(async () => { throw { code: "token=abc123" }; });
  assert.ok(!status.textContent.includes("abc123"));
});
