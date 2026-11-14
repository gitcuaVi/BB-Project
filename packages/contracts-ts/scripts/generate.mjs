/**
 * Sinh TypeScript types và validator runtime từ contracts/json-schema (nguồn thật).
 *
 *   node scripts/generate.mjs          # ghi src/generated/*
 *   node scripts/generate.mjs --check  # fail nếu file đã commit lệch với schema (CI drift check)
 *
 * Types: mỗi schema top-level → một type gốc (tên PascalCase của file), mỗi `$defs` → một type.
 * Pattern `allOf: [{ if: { properties: { k: { const | enum } } }, then: { properties } }]` được dựng
 * thành discriminated union theo `k`; các ràng buộc if/then khác (bắt buộc/cấm field) chỉ được
 * kiểm ở validator runtime. Vì vậy dữ liệu ngoài process phải qua validator trước khi dùng type.
 *
 * Validators: Ajv standalone (không eval/new Function, chạy được dưới CSP chặt), không có import
 * runtime: helper của Ajv và format `date-time`/`uri` được nhúng vào file sinh ra.
 */
import { mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { Ajv2020 } from "ajv/dist/2020.js";
import standaloneCode from "ajv/dist/standalone/index.js";
import formatsModule from "ajv-formats";

const require = createRequire(import.meta.url);
const schemaDir = fileURLToPath(new URL("../../../contracts/json-schema", import.meta.url));
const outDir = fileURLToPath(new URL("../src/generated", import.meta.url));
const HEADER = "// Sinh bởi packages/contracts-ts/scripts/generate.mjs từ contracts/json-schema. Không sửa tay.\n";

const readJson = (path) => JSON.parse(readFileSync(path, "utf8"));
const pascal = (value) => value.replace(/(^|[-_])([a-z0-9])/g, (_, __, letter) => letter.toUpperCase());

function loadSchemas() {
  const list = (dir, isShared) =>
    readdirSync(dir)
      .filter((file) => file.endsWith(".schema.json"))
      .sort()
      .map((file) => {
        const match = /^(?<name>[a-z0-9-]+)\.v(?<major>\d+)\.schema\.json$/.exec(file);
        if (match === null) throw new Error(`bad schema file name ${file}`);
        return { file, name: match.groups.name, major: Number(match.groups.major), isShared, document: readJson(join(dir, file)) };
      });
  return [...list(join(schemaDir, "shared"), true), ...list(schemaDir, false)];
}

// ---------------------------------------------------------------- types

class TypeEmitter {
  constructor(schemas) {
    this.schemas = schemas;
    this.byId = new Map(schemas.map((schema) => [schema.document.$id, schema]));
    this.names = new Set();
    this.output = [];
  }

  rootName(schema) {
    return pascal(schema.name);
  }

  defName(schema, def) {
    return schema.isShared ? pascal(def) : `${pascal(schema.name)}${pascal(def)}`;
  }

  resolveRef(ref, current) {
    const [id, pointer = ""] = ref.split("#");
    const target = id === "" ? current : this.byId.get(id);
    if (target === undefined) throw new Error(`unresolved $ref ${ref}`);
    if (pointer === "") return this.rootName(target);
    const match = /^\/\$defs\/([a-z0-9_]+)$/.exec(pointer);
    if (match === null || target.document.$defs?.[match[1]] === undefined) throw new Error(`unsupported $ref ${ref}`);
    return this.defName(target, match[1]);
  }

  literal(value) {
    return JSON.stringify(value);
  }

  type(node, current, depth) {
    if (node === true) return "unknown";
    if (node === false) return "never";
    if (node.$ref !== undefined) return this.resolveRef(node.$ref, current);
    if (node.const !== undefined) return this.literal(node.const);
    if (node.enum !== undefined) return node.enum.map((value) => this.literal(value)).join(" | ");
    const union = node.oneOf ?? node.anyOf;
    if (union !== undefined) return union.map((member) => this.wrap(this.type(member, current, depth))).join(" | ");
    const types = Array.isArray(node.type) ? node.type : node.type === undefined ? [] : [node.type];
    if (types.length > 1) return types.map((type) => this.type({ ...node, type }, current, depth)).join(" | ");
    switch (types[0]) {
      case "string":
        return "string";
      case "integer":
      case "number":
        return "number";
      case "boolean":
        return "boolean";
      case "null":
        return "null";
      case "array":
        return `readonly ${this.wrap(node.items === undefined ? "unknown" : this.type(node.items, current, depth))}[]`;
      case "object":
        return this.object(node, current, depth);
      default:
        return node.properties !== undefined ? this.object(node, current, depth) : "unknown";
    }
  }

  wrap(type) {
    return /[|&]/.test(type) && !/^\{[\s\S]*\}$/.test(type) ? `(${type})` : type;
  }

  /** Nhánh discriminator của allOf: [{ key, values, overrides }]. */
  discriminatorBranches(node) {
    const branches = [];
    for (const item of node.allOf ?? []) {
      const conditions = Object.entries(item.if?.properties ?? {});
      if (conditions.length !== 1 || item.then?.properties === undefined) continue;
      const [key, condition] = conditions[0];
      const values = condition.const !== undefined ? [condition.const] : condition.enum;
      if (!Array.isArray(values)) continue;
      const overrides = Object.fromEntries(Object.entries(item.then.properties).filter(([, value]) => value !== true));
      if (Object.keys(overrides).length > 0) branches.push({ key, values, overrides });
    }
    return branches;
  }

  members(properties, required, current, depth, skip = new Set()) {
    const indent = "  ".repeat(depth + 1);
    return Object.entries(properties)
      .filter(([key]) => !skip.has(key))
      .map(([key, value]) => {
        const description = typeof value === "object" && value.description ? `${indent}/** ${value.description.replaceAll("*/", "* /")} */\n` : "";
        if (value === false) return `${description}${indent}readonly ${key}?: never;`;
        const optional = required.has(key) ? "" : "?";
        return `${description}${indent}readonly ${key}${optional}: ${this.type(value, current, depth + 1)};`;
      });
  }

  object(node, current, depth) {
    const properties = node.properties ?? {};
    const required = new Set(node.required ?? []);
    const indent = "  ".repeat(depth);
    if (Object.keys(properties).length === 0) {
      if (node.additionalProperties === false) return "Record<string, never>";
      const valueType = typeof node.additionalProperties === "object" ? this.type(node.additionalProperties, current, depth) : "unknown";
      return `Readonly<Record<string, ${valueType}>>`;
    }
    const branches = this.discriminatorBranches(node);
    const keys = new Set(branches.map((branch) => branch.key));
    if (keys.size !== 1) {
      return `{\n${this.members(properties, required, current, depth).join("\n")}\n${indent}}`;
    }
    const [key] = keys;
    const base = properties[key];
    const allValues = base?.enum ?? (base?.const !== undefined ? [base.const] : null);
    if (allValues === null) throw new Error(`discriminator ${key} must be an enum or const`);
    const overridden = new Set(branches.flatMap((branch) => Object.keys(branch.overrides)));
    const rest = this.members(properties, required, current, depth, new Set([key, ...overridden]));
    const variants = allValues.map((value) => {
      const merged = { ...Object.fromEntries([...overridden].filter((name) => name in properties).map((name) => [name, properties[name]])) };
      for (const branch of branches) {
        if (branch.values.includes(value)) Object.assign(merged, branch.overrides);
      }
      const lines = [`${indent}    readonly ${key}: ${this.literal(value)};`, ...this.members(merged, required, current, depth + 1)];
      return `${indent}  | {\n${lines.join("\n")}\n${indent}    }`;
    });
    return `{\n${rest.join("\n")}\n${indent}} & (\n${variants.join("\n")}\n${indent})`;
  }

  declare(name, node, current, description) {
    if (this.names.has(name)) throw new Error(`type name collision: ${name}`);
    this.names.add(name);
    const doc = description ? `/** ${description.replaceAll("*/", "* /")} */\n` : "";
    this.output.push(`${doc}export type ${name} = ${this.type(node, current, 0)};\n`);
  }

  emit() {
    for (const schema of this.schemas) {
      this.output.push(`// ---- ${schema.file}\n`);
      if (!schema.isShared) this.declare(this.rootName(schema), schema.document, schema, schema.document.description);
      for (const [def, node] of Object.entries(schema.document.$defs ?? {})) {
        this.declare(this.defName(schema, def), node, schema, node.description);
      }
    }
    return HEADER + "/* eslint-disable */\n\n" + this.output.join("\n");
  }
}

// ---------------------------------------------------------------- validators

/** Trích nguyên văn date-time/uri từ ajv-formats (MIT) để file sinh ra không có import runtime. */
function inlineFormats() {
  const source = readFileSync(require.resolve("ajv-formats/dist/formats.js"), "utf8");
  const start = source.indexOf("function isLeapYear");
  const uriStart = source.indexOf("function uri(str)");
  const end = source.indexOf("\n}\n", uriStart);
  if (start < 0 || uriStart < 0 || end < 0) throw new Error("ajv-formats layout changed; update inlineFormats()");
  const license = "/*\n * date-time và uri: trích từ ajv-formats (https://github.com/ajv-validator/ajv-formats),\n * MIT License, Copyright (c) 2020 Evgeny Poberezkin.\n */\n";
  // `uniqueItems` của Ajv cần so sánh sâu; dữ liệu đã là JSON nên chỉ có object/array/primitive.
  const jsonEqual = `function jsonEqual(left, right) {
  if (left === right) return true;
  if (typeof left !== "object" || typeof right !== "object" || left === null || right === null) return false;
  if (Array.isArray(left) !== Array.isArray(right)) return false;
  const leftKeys = Object.keys(left);
  if (leftKeys.length !== Object.keys(right).length) return false;
  return leftKeys.every((key) => Object.prototype.hasOwnProperty.call(right, key) && jsonEqual(left[key], right[key]));
}\n`;
  return `${license}${source.slice(start, end + 2)}\nconst fullFormats = { "date-time": { validate: getDateTime(true) }, uri };\n${jsonEqual}`;
}

const VALIDATOR_INTERFACE =
  "export interface GeneratedValidator {\n  (data: unknown): boolean;\n  errors?: readonly { readonly instancePath: string; readonly message?: string }[] | null;\n}\n";

/** Ajv standalone cho đúng một schema; mỗi file độc lập để bundle chỉ chứa validator được import. */
function standaloneFor(schemas, schema) {
  const ajv = new Ajv2020({ strict: true, allErrors: false, code: { source: true, esm: true } });
  formatsModule.default(ajv, ["date-time", "uri"]);
  for (const each of schemas) ajv.addSchema(each.document);
  const name = `validate${pascal(schema.name)}`;
  const code = standaloneCode
    .default(ajv, { [name]: schema.document.$id })
    .replaceAll("\r\n", "\n")
    .replace(/const (\w+) = require\("ajv\/dist\/runtime\/ucs2length"\)\.default;/g, "const $1 = (value) => Array.from(value).length;")
    .replace(/const (\w+) = require\("ajv-formats\/dist\/formats"\)\.fullFormats/g, "const $1 = fullFormats")
    .replace(/const (\w+) = require\("ajv\/dist\/runtime\/equal"\)\.default;/g, "const $1 = jsonEqual;");
  if (code.includes("require(")) throw new Error(`unhandled require() in generated validator for ${schema.name}`);
  return {
    name,
    code: `${HEADER}/* eslint-disable */\n// @ts-nocheck\n${inlineFormats()}${code}`,
    declarations: `${HEADER}import type { GeneratedValidator } from "../validators.js";\nexport declare const ${name}: GeneratedValidator;\n`,
  };
}

function generateValidators(schemas) {
  const files = {};
  const names = [];
  for (const schema of schemas.filter((each) => !each.isShared)) {
    const generated = standaloneFor(schemas, schema);
    files[`validators/${schema.name}.js`] = generated.code;
    files[`validators/${schema.name}.d.ts`] = generated.declarations;
    names.push([generated.name, schema.name]);
  }
  files["validators.js"] = HEADER + names.map(([name, file]) => `export { ${name} } from "./validators/${file}.js";\n`).join("");
  files["validators.d.ts"] =
    HEADER + VALIDATOR_INTERFACE + "\n" + names.map(([name, file]) => `export { ${name} } from "./validators/${file}.js";\n`).join("");
  return files;
}

// ---------------------------------------------------------------- main

const schemas = loadSchemas();
const files = {
  "types.ts": new TypeEmitter(schemas).emit(),
  ...generateValidators(schemas),
  "schema-versions.ts":
    HEADER +
    "/** Major version (`schema_version`) mà package này hiểu, theo tên schema. */\nexport const SCHEMA_VERSIONS = {\n" +
    schemas
      .filter((schema) => !schema.isShared)
      .map((schema) => `  ${JSON.stringify(schema.name)}: ${schema.major},\n`)
      .join("") +
    "} as const;\n\nexport type ContractName = keyof typeof SCHEMA_VERSIONS;\n",
};

if (process.argv.includes("--check")) {
  const listGenerated = (dir, prefix = "") =>
    readdirSync(dir, { withFileTypes: true }).flatMap((entry) =>
      entry.isDirectory() ? listGenerated(join(dir, entry.name), `${prefix}${entry.name}/`) : [`${prefix}${entry.name}`],
    );
  const extra = listGenerated(outDir).filter((file) => !(file in files));
  if (extra.length > 0) {
    process.stderr.write(`Unexpected generated files (schema removed?): ${extra.join(", ")}
Run: npm run generate
`);
    process.exit(1);
  }
  const stale = Object.entries(files).filter(([file, content]) => {
    try {
      return readFileSync(join(outDir, file), "utf8").replaceAll("\r\n", "\n") !== content;
    } catch {
      return true;
    }
  });
  if (stale.length > 0) {
    process.stderr.write(`Generated contract files are out of date: ${stale.map(([file]) => file).join(", ")}\nRun: npm run generate\n`);
    process.exit(1);
  }
  process.stdout.write("Generated contract files are up to date.\n");
} else {
  rmSync(outDir, { recursive: true, force: true });
  mkdirSync(join(outDir, "validators"), { recursive: true });
  for (const [file, content] of Object.entries(files)) writeFileSync(join(outDir, file), content);
  process.stdout.write(`Generated ${Object.keys(files).length} files in ${outDir}\n`);
}
