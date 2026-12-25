import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

const script = readFileSync(new URL("../shell/obs-link.js", import.meta.url));
let sequence = 0;

const obs = (extra = {}) => ({
  is_connected: false, is_reconnecting: false, obs_version: null, music_input: null, error_code: null,
  restore_pending: false, ...extra,
});
const secrets = (is_configured = false) => [
  { kind: "openai_api_key", is_configured: false },
  { kind: "obs_websocket_password", is_configured },
];

async function runWindow(handler, saved = null) {
  const ids = ["status", "form", "port", "music-input", "duck-db", "password", "connect", "disconnect", "feedback"];
  const elements = new Map(ids.map((id) => [id, {
    hidden: false, disabled: false, textContent: "", value: "", placeholder: "", dataset: {},
    listeners: new Map(),
    addEventListener(event, callback) { this.listeners.set(event, callback); },
  }]));
  const selectors = Object.fromEntries(ids.map((id) => [`#obs-${id}`, id]));
  globalThis.document = { querySelector: (selector) => elements.get(selectors[selector]) };
  const calls = [];
  globalThis.window = {
    __TAURI__: { core: { invoke: async (command, args) => {
      calls.push([command, args]);
      if (command === "obs_settings") return saved;
      return handler(command, args);
    } } },
    addEventListener: () => {},
  };
  await import(`data:text/javascript;base64,${script.toString("base64")}#${sequence++}`);
  const element = (id) => elements.get(id);
  const submit = () => element("form").listeners.get("submit")({ preventDefault() {} });
  return { calls, element, submit, click: (id) => element(id).listeners.get("click")() };
}

const fillForm = (element, { port = "4455", input = "Music", duck = "-25", password = "" } = {}) => {
  element("port").value = port;
  element("music-input").value = input;
  element("duck-db").value = duck;
  element("password").value = password;
};

test("starts disconnected and says OBS is optional", async () => {
  const { element } = await runWindow((command) => (command === "obs_status" ? obs() : secrets()));
  assert.match(element("status").textContent, /Chưa kết nối OBS \(không bắt buộc\)/);
  // Optional means nothing is wrong and nothing is waiting.
  assert.equal(element("status").dataset.tone, "idle");
  assert.equal(element("disconnect").disabled, true);
  assert.equal(element("disconnect").hidden, true);
  assert.equal(element("connect").disabled, false);
});

test("restores the saved settings into the form", async () => {
  const { element } = await runWindow(
    (command) => (command === "obs_status" ? obs() : secrets()),
    { port: 4466, music_input: "Nhạc nền", duck_db: -18 },
  );
  assert.equal(element("port").value, "4466");
  assert.equal(element("music-input").value, "Nhạc nền");
  assert.equal(element("duck-db").value, "-18");
});

test("sends the password to the vault, clears the field and connects", async () => {
  const state = { status: obs() };
  const { element, submit, calls } = await runWindow((command) => {
    if (command === "connect_obs") {
      state.status = obs({ is_connected: true, obs_version: "31.0.0", music_input: "Music" });
      return state.status;
    }
    return command === "obs_status" ? state.status : secrets(true);
  });
  fillForm(element, { password: "s3cret-pass" });
  await submit();
  assert.equal(element("password").value, "");
  const names = calls.map(([command]) => command);
  assert.ok(names.indexOf("save_secret") < names.indexOf("connect_obs"));
  assert.deepEqual(calls.find(([command]) => command === "save_secret")[1],
    { kind: "obs_websocket_password", value: "s3cret-pass" });
  assert.deepEqual(calls.find(([command]) => command === "connect_obs")[1],
    { port: 4455, musicInput: "Music", duckDb: -25 });
  assert.match(element("status").textContent, /Đã kết nối OBS 31\.0\.0/);
  assert.equal(element("status").dataset.tone, "good");
  assert.equal(element("disconnect").disabled, false);
  // Nothing the host returns carries the password back into the page.
  assert.ok(!element("status").textContent.includes("s3cret-pass"));
});

test("does not touch the vault when no new password was typed", async () => {
  const { element, submit, calls } = await runWindow((command) => {
    if (command === "connect_obs") return obs({ is_connected: true, obs_version: "31", music_input: "Music" });
    return command === "obs_status" ? obs() : secrets(true);
  });
  fillForm(element);
  await submit();
  assert.ok(!calls.some(([command]) => command === "save_secret"));
});

test("rejects invalid form values before calling the host", async () => {
  for (const bad of [{ port: "0" }, { port: "70000" }, { input: "  " }, { duck: "5" }, { duck: "-101" }, { duck: "x" }]) {
    const { element, submit, calls } = await runWindow((command) => (command === "obs_status" ? obs() : secrets()));
    fillForm(element, bad);
    await submit();
    assert.ok(!calls.some(([command]) => command === "connect_obs"), JSON.stringify(bad));
    assert.match(element("feedback").textContent, /không hợp lệ/);
  }
});

test("explains each failure and never echoes an unknown one", async () => {
  const cases = [
    ["obs_unreachable", /Hãy mở OBS/],
    ["obs_auth_failed", /từ chối mật khẩu/],
    ["obs_input_not_found", /tên nguồn nhạc nền/],
  ];
  for (const [code, pattern] of cases) {
    const { element, submit } = await runWindow((command) => {
      if (command === "connect_obs") throw code;
      return command === "obs_status" ? obs() : secrets();
    });
    fillForm(element);
    await submit();
    assert.match(element("feedback").textContent, pattern, code);
  }
  const unknown = await runWindow((command) => {
    if (command === "connect_obs") throw "password=hunter2";
    return command === "obs_status" ? obs() : secrets();
  });
  fillForm(unknown.element);
  await unknown.submit();
  assert.ok(!unknown.element("feedback").textContent.includes("hunter2"));
});

test("says Studio is retrying when OBS was lost, and that the music may be low", async () => {
  const idle = await runWindow((command) => (command === "obs_status"
    ? obs({ is_reconnecting: true, error_code: "obs_closed" }) : secrets()));
  assert.match(idle.element("status").textContent, /đang thử nối lại/);
  assert.equal(idle.element("status").dataset.tone, "wait");
  assert.equal(idle.element("disconnect").disabled, false);
  assert.equal(idle.element("disconnect").hidden, false);
  assert.equal(idle.element("connect").textContent, "Kết nối lại");

  const low = await runWindow((command) => (command === "obs_status"
    ? obs({ is_reconnecting: true, restore_pending: true, error_code: "obs_closed" }) : secrets()));
  assert.match(low.element("status").textContent, /nhạc đang nhỏ/);
  assert.match(low.element("status").textContent, /khôi phục âm lượng/);
});

test("when nothing is retrying, a pending restore asks the person to reconnect", async () => {
  const { element } = await runWindow((command) => (command === "obs_status"
    ? obs({ restore_pending: true, error_code: "obs_closed" }) : secrets()));
  assert.match(element("status").textContent, /Nhạc có thể còn nhỏ/);
  assert.equal(element("status").dataset.tone, "bad");
  assert.match(element("status").textContent, /kết nối lại OBS/);
});

test("disconnecting calls the host and refreshes", async () => {
  const state = { status: obs({ is_connected: true, obs_version: "31", music_input: "Music" }) };
  const { element, click, calls } = await runWindow((command) => {
    if (command === "disconnect_obs") { state.status = obs(); return state.status; }
    return command === "obs_status" ? state.status : secrets();
  });
  assert.equal(element("disconnect").disabled, false);
  await click("disconnect");
  assert.ok(calls.some(([command]) => command === "disconnect_obs"));
  assert.equal(element("disconnect").disabled, true);
  assert.equal(element("disconnect").hidden, true);
});

test("a disconnect that works takes away the answer of the action before it", async () => {
  const { element, submit, click } = await runWindow((command) => (command === "obs_status"
    ? obs({ is_connected: true, obs_version: "31", music_input: "Music" }) : secrets()));
  fillForm(element, { port: "0" });
  await submit();
  assert.equal(element("feedback").hidden, false);
  await click("disconnect");
  assert.equal(element("feedback").hidden, true);
});

test("shows the password as saved without ever showing it", async () => {
  const { element } = await runWindow((command) => (command === "obs_status" ? obs() : secrets(true)));
  assert.match(element("password").placeholder, /Đã lưu/);
  assert.equal(element("password").value, "");
});
