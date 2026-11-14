import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { describe, it } from "node:test";
import { findBreakingChanges } from "../tools/schema-compatibility.ts";
import { loadSchemas, loadSharedSchemas } from "./contract-registry.ts";

const CONTRACTS_ROOT = fileURLToPath(new URL("..", import.meta.url));

const base = {
  type: "object",
  additionalProperties: false,
  required: ["schema_version", "event_id"],
  properties: {
    schema_version: { const: 1 },
    event_id: { type: "string", minLength: 1, maxLength: 256 },
    platform: { type: "string", enum: ["youtube", "tiktok"] },
    text: { type: "string", maxLength: 500, description: "Comment." },
  },
} as const;

type Mutable = Record<string, any>;

function mutated(change: (schema: Mutable) => void): Mutable {
  const copy = structuredClone(base) as Mutable;
  change(copy);
  return copy;
}

function reasons(after: Mutable): string[] {
  return findBreakingChanges(structuredClone(base) as Mutable, after).map((change) => `${change.path}: ${change.reason}`);
}

describe("schema compatibility: breaking changes", () => {
  const breaking: Array<[string, (schema: Mutable) => void]> = [
    ["removing a property", (schema) => delete schema.properties.text],
    ["adding a required field", (schema) => schema.required.push("platform")],
    ["removing an enum value", (schema) => (schema.properties.platform.enum = ["youtube"])],
    ["changing a type", (schema) => (schema.properties.event_id.type = "integer")],
    ["lowering maxLength", (schema) => (schema.properties.text.maxLength = 300)],
    ["raising minLength", (schema) => (schema.properties.event_id.minLength = 2)],
    ["changing const", (schema) => (schema.properties.schema_version.const = 2)],
    ["adding a pattern", (schema) => (schema.properties.event_id.pattern = "^evt-")],
    ["adding an allOf constraint", (schema) => (schema.allOf = [{ required: ["text"] }])],
  ];

  for (const [label, change] of breaking) {
    it(`flags ${label}`, () => {
      assert.ok(reasons(mutated(change)).length > 0, label);
    });
  }

  it("flags removing a $defs entry that other schemas may reference", () => {
    const before = { $defs: { opaque_id: { type: "string" }, platform: { enum: ["youtube"] } } };
    const after = { $defs: { opaque_id: { type: "string" } } };
    assert.deepEqual(findBreakingChanges(before, after), [{ path: "#/$defs/platform", reason: "$defs entry removed" }]);
  });

  it("reports the exact path of a nested change", () => {
    assert.deepEqual(reasons(mutated((schema) => (schema.properties.text.maxLength = 300))), [
      "#/properties/text: maxLength narrowed 500 → 300",
    ]);
  });
});

describe("schema compatibility: compatible changes", () => {
  const compatible: Array<[string, (schema: Mutable) => void]> = [
    ["adding an optional property", (schema) => (schema.properties.avatar_url = { type: "string" })],
    ["adding an enum value", (schema) => schema.properties.platform.enum.push("simulator")],
    ["raising maxLength", (schema) => (schema.properties.text.maxLength = 1000)],
    ["lowering minLength", (schema) => (schema.properties.event_id.minLength = 0)],
    ["editing descriptions", (schema) => (schema.properties.text.description = "Nội dung comment.")],
    ["dropping a required field", (schema) => (schema.required = ["schema_version"])],
  ];
  for (const [label, change] of compatible) {
    it(`accepts ${label}`, () => {
      assert.deepEqual(reasons(mutated(change)), []);
    });
  }
});

describe("released contract list", () => {
  const released = (JSON.parse(readFileSync(join(CONTRACTS_ROOT, "compat/released-schemas.json"), "utf8")) as { released: string[] }).released;

  it("points only at existing schema files", () => {
    const missing = released.filter((schemaPath) => !existsSync(join(CONTRACTS_ROOT, "json-schema", schemaPath)));
    assert.deepEqual(missing, []);
  });

  it("covers every current schema so none can change silently", () => {
    const all = [
      ...loadSharedSchemas().map((schema) => `shared/${schema.fileName}`),
      ...loadSchemas().map((schema) => schema.fileName),
    ];
    assert.deepEqual(all.filter((schemaPath) => !released.includes(schemaPath)), []);
  });

  it("finds no breaking change when a released schema is compared with itself", () => {
    for (const schemaPath of released) {
      const document = JSON.parse(readFileSync(join(CONTRACTS_ROOT, "json-schema", schemaPath), "utf8"));
      assert.deepEqual(findBreakingChanges(document, structuredClone(document)), [], schemaPath);
    }
  });
});
