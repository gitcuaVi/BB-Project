/**
 * Sinh validator ESM từ contracts/json-schema bằng Ajv standalone, để overlay validate message ở
 * runtime mà không cần `eval`/`new Function` (giữ được CSP chặt trong OBS Browser Source).
 *
 *   node scripts/generate-validators.mjs          # ghi src/contract/validators.generated.js
 *   node scripts/generate-validators.mjs --check  # fail nếu file đã commit lệch với schema
 */
import { readFileSync, readdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { Ajv2020 } from "ajv/dist/2020.js";
import standaloneCode from "ajv/dist/standalone/index.js";
import formatsModule from "ajv-formats";

const schemaDir = fileURLToPath(new URL("../../../contracts/json-schema", import.meta.url));
const output = fileURLToPath(new URL("../src/contract/validators.generated.js", import.meta.url));

const readJson = (path) => JSON.parse(readFileSync(path, "utf8"));
const ajv = new Ajv2020({ strict: true, allErrors: false, code: { source: true, esm: true, lines: true } });
formatsModule.default(ajv, ["date-time", "uri"]);
for (const file of readdirSync(join(schemaDir, "shared")).sort()) {
  ajv.addSchema(readJson(join(schemaDir, "shared", file)));
}
const exported = {
  validateGameSnapshot: "game-snapshot.v1.schema.json",
  validateOverlayDelta: "overlay-delta.v1.schema.json",
  validateStateSyncClientMessage: "state-sync-client-message.v1.schema.json",
};
const refs = {};
for (const [name, file] of Object.entries(exported)) {
  const schema = readJson(join(schemaDir, file));
  ajv.addSchema(schema);
  refs[name] = schema.$id;
}
const header =
  "// Sinh bởi scripts/generate-validators.mjs từ contracts/json-schema. Không sửa tay.\n/* eslint-disable */\n// @ts-nocheck\n" +
  'import { fullFormats } from "ajv-formats/dist/formats.js";\n';

/** Ajv standalone vẫn sinh `require` cho helper runtime; thay bằng code ESM tương đương. */
function toBrowserEsm(source) {
  const converted = source
    .replace(
      /const (\w+) = require\("ajv\/dist\/runtime\/ucs2length"\)\.default;/g,
      // Giống ucs2length của Ajv: độ dài theo code point (cặp surrogate tính là 1).
      "const $1 = (value) => Array.from(value).length;",
    )
    .replace(/const (\w+) = require\("ajv-formats\/dist\/formats"\)\.fullFormats/g, "const $1 = fullFormats");
  if (converted.includes("require(")) {
    throw new Error("Unhandled require() in generated validators; extend toBrowserEsm()");
  }
  return converted;
}

const code = header + toBrowserEsm(standaloneCode.default(ajv, refs).replaceAll("\r\n", "\n"));

if (process.argv.includes("--check")) {
  const current = readFileSync(output, "utf8").replaceAll("\r\n", "\n");
  if (current !== code) {
    process.stderr.write("validators.generated.js is out of date; run: node scripts/generate-validators.mjs\n");
    process.exit(1);
  }
  process.stdout.write("validators.generated.js is up to date.\n");
} else {
  writeFileSync(output, code);
  process.stdout.write(`wrote ${output}\n`);
}
