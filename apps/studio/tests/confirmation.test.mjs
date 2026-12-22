import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { test } from "node:test";

const shell = new URL("../shell/", import.meta.url);
const capabilities = new URL("../src-tauri/capabilities/", import.meta.url);

// tauri-plugin-dialog replaces window.confirm with an async call to its own command. Without the
// await the Promise is always truthy, and without the permission the call never shows a dialog.
test("every confirmation waits for the native dialog", () => {
  const calls = readdirSync(shell).filter((name) => name.endsWith(".js")).flatMap((name) => (
    [...readFileSync(new URL(name, shell), "utf8").matchAll(/.*window\.confirm\(.*/g)].map(([line]) => `${name}: ${line.trim()}`)
  ));
  assert.equal(calls.length, 5);
  assert.deepEqual(calls.filter((line) => !/\(await window\.confirm\(".+"\)\) !== true/.test(line)), []);
});

test("only the main window may open the confirmation dialog", () => {
  const granting = readdirSync(capabilities).map((name) => JSON.parse(readFileSync(new URL(name, capabilities), "utf8")))
    .filter(({ permissions }) => permissions.some((permission) => String(permission).startsWith("dialog:")));
  assert.deepEqual(granting.map(({ windows, permissions }) => ({ windows, permissions })),
    [{ windows: ["main"], permissions: ["dialog:allow-message"] }]);
  const { app } = JSON.parse(readFileSync(new URL("../src-tauri/tauri.conf.json", import.meta.url), "utf8"));
  assert.ok(app.security.capabilities.includes("confirmation"));
});
