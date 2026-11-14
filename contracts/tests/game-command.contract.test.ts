import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { loadFixtures, loadSchemas, type ContractSchema } from "./contract-registry.ts";

function requireSchema(name: string): ContractSchema {
  const schema = loadSchemas().find((candidate) => candidate.name === name);
  assert.ok(schema, `${name} schema must exist`);
  return schema;
}

function enumValues(schema: ContractSchema, property: string): readonly string[] {
  const properties = schema.document.properties as Record<string, { enum?: string[] }>;
  const values = properties[property]?.enum;
  assert.ok(values, `${schema.name}.${property} must be an enum`);
  return values;
}

function validFixtureValues(schemaName: string, property: string): Set<unknown> {
  return new Set(
    loadFixtures(schemaName)
      .filter((fixture) => fixture.folder === "valid")
      .map((fixture) => (fixture.message as Record<string, unknown>)[property]),
  );
}

describe("game-command v1 fixture coverage", () => {
  it("has a valid fixture for every command_type", () => {
    const covered = validFixtureValues("game-command", "command_type");
    const missing = enumValues(requireSchema("game-command"), "command_type").filter((type) => !covered.has(type));
    assert.deepEqual(missing, []);
  });

  it("has a valid fixture for every result outcome", () => {
    const covered = validFixtureValues("game-command-result", "outcome");
    const missing = enumValues(requireSchema("game-command-result"), "outcome").filter((outcome) => !covered.has(outcome));
    assert.deepEqual(missing, []);
  });
});
