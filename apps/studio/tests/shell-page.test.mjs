import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { test } from "node:test";

const shell = new URL("../shell/", import.meta.url);
const overlay = new URL("../../overlay/", import.meta.url);
const html = readFileSync(new URL("index.html", shell), "utf8");
const scripts = readdirSync(shell).filter((name) => name.endsWith(".js"));
const { app, bundle } = JSON.parse(readFileSync(new URL("../src-tauri/tauri.conf.json", import.meta.url), "utf8"));
const matches = (text, pattern) => [...text.matchAll(pattern)].map(([, value]) => value);
const ids = matches(html, /\sid="([^"]+)"/g);

test("every id is unique and every in-page link leads somewhere", () => {
  assert.deepEqual(ids.filter((id, index) => ids.indexOf(id) !== index), []);
  const targets = [...matches(html, /href="#([^"]+)"/g), ...matches(html, /aria-labelledby="([^"]+)"/g),
    ...matches(html, /\sfor="([^"]+)"/g), ...matches(html, /data-mirrors="([^"]+)"/g)];
  assert.ok(targets.length > 20);
  assert.deepEqual(targets.filter((id) => !ids.includes(id)), []);
});

test("the page has every element its scripts look up", () => {
  const wanted = scripts.flatMap((name) => matches(readFileSync(new URL(name, shell), "utf8"), /querySelector\("#([\w-]+)"\)/g)
    .map((id) => ({ name, id })));
  assert.ok(wanted.length > 60);
  assert.deepEqual(wanted.filter(({ id }) => !ids.includes(id)), []);
});

test("the page loads every script and stylesheet and nothing else", () => {
  assert.deepEqual(matches(html, /<script type="module" src="([^"]+)"><\/script>/g).sort(), [...scripts].sort());
  const styles = readdirSync(shell).filter((name) => name.endsWith(".css"));
  assert.deepEqual(matches(html, /<link rel="stylesheet" href="([^"]+)">/g).sort(), styles.sort());
});

// The policy of the packaged app drops all of these without any visible error.
test("the page needs nothing its security policy blocks", () => {
  assert.doesNotMatch(html, /\sstyle="|<style|\son\w+="|<script(?! type="module" src=)|<img|<iframe/);
  const directives = new Map(app.security.csp.split(";").map((part) => part.trim().split(/\s+/)).map(([name, ...values]) => [name, values]));
  assert.deepEqual(directives.get("default-src"), ["'none'"]);
  assert.deepEqual(directives.get("script-src"), ["'self'"]);
  assert.deepEqual(directives.get("style-src"), ["'self'"]);
});

// ADR 0061: the policy of the page allows no font file, so a font named here would silently not load.
test("the page uses the Windows font only", () => {
  const styles = readdirSync(shell).filter((name) => name.endsWith(".css")).map((name) => readFileSync(new URL(name, shell), "utf8")).join("\n");
  assert.doesNotMatch(styles, /@font-face|url\(/);
  assert.match(styles, /--font: "Segoe UI", sans-serif;/);
});

test("every colour and size a style names is defined", () => {
  const styles = readdirSync(shell).filter((name) => name.endsWith(".css")).map((name) => readFileSync(new URL(name, shell), "utf8")).join("\n");
  const defined = new Set(matches(styles, /(--[\w-]+):/g));
  assert.deepEqual([...new Set(matches(styles, /var\((--[\w-]+)/g))].filter((name) => !defined.has(name)), []);
});

const tokens = (path) => new Map([...readFileSync(path, "utf8").matchAll(/(--color-[\w-]+):\s*([^;]+);/g)].map(([, name, value]) => [name, value]));

// Without these Windows draws a white title bar above a dark page and flashes white before the page loads.
test("the window frame is as dark as the page", () => {
  const [main] = app.windows;
  assert.equal(main.theme, "Dark");
  assert.equal(main.backgroundColor, tokens(new URL("theme.css", shell)).get("--color-ink"));
});

// Windows stretches the nearest frame when one is missing: 16–48 px for the title bar and the tray at
// 100–200 % scaling, 256 px for the installer and Explorer.
test("the app icon has a frame for every size Windows asks for", () => {
  const [path] = bundle.icon;
  const icon = readFileSync(new URL(`../src-tauri/${path}`, import.meta.url));
  const frames = Array.from({ length: icon.readUInt16LE(4) }, (_, index) => icon[6 + index * 16] || 256);
  assert.deepEqual([16, 20, 24, 32, 40, 48, 64, 256].filter((size) => !frames.includes(size)), []);
});

test("the window icon and the page header carry the same mark", () => {
  const shapes = (svg) => matches(svg, /<(?:rect|path)([^>]*)\/>/g).map((attributes) => matches(attributes, /\s((?:y|width|height|rx|d)="[^"]+")/g).join(" "));
  const icon = shapes(readFileSync(new URL("../src-tauri/icons/icon.svg", import.meta.url), "utf8"));
  assert.equal(icon.length, 3);
  assert.deepEqual(shapes(html.match(/<svg class="brand__mark"[\s\S]*?<\/svg>/)[0]), icon);
});

// The operator sees the same colour on this screen and on stage for the same thing.
test("colours that share a name with the Overlay keep its value", () => {
  const stage = tokens(new URL("src/styles/theme.css", overlay));
  const shared = [...tokens(new URL("theme.css", shell))].filter(([name]) => stage.has(name));
  for (const name of ["--color-success", "--color-accent", "--color-danger"]) assert.ok(shared.some(([shown]) => shown === name), name);
  assert.deepEqual(shared.filter(([name, value]) => stage.get(name) !== value), []);
});
