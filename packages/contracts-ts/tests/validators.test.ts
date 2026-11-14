import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { describe, it } from "node:test";
import * as validators from "../src/generated/validators.js";
import { SCHEMA_VERSIONS, type ContractName } from "../src/generated/schema-versions.ts";
import { checkSchemaVersion, parseContract } from "../src/index.ts";

const FIXTURES = fileURLToPath(new URL("../../../contracts/fixtures", import.meta.url));
const pascal = (name: string) => name.replace(/(^|-)([a-z0-9])/g, (_, __, letter: string) => letter.toUpperCase());

function validatorFor(contract: string): validators.GeneratedValidator {
  const validator = (validators as Record<string, validators.GeneratedValidator | undefined>)[`validate${pascal(contract)}`];
  assert.ok(validator, `missing validator for ${contract}`);
  return validator;
}

describe("generated validators agree with every contract fixture", () => {
  for (const contract of Object.keys(SCHEMA_VERSIONS)) {
    for (const folder of ["valid", "invalid"] as const) {
      const dir = join(FIXTURES, contract, folder);
      const files = readdirSync(dir).filter((file) => file.endsWith(".json"));
      it(`${contract}/${folder} (${files.length} fixtures)`, () => {
        assert.ok(files.length > 0);
        const validate = validatorFor(contract);
        for (const file of files) {
          const fixture = JSON.parse(readFileSync(join(dir, file), "utf8")) as { expected_valid: boolean; message: unknown };
          assert.equal(validate(fixture.message), fixture.expected_valid, `${contract}/${folder}/${file}`);
        }
      });
    }
  }
});

describe("version helpers", () => {
  it("knows the major version of every released schema", () => {
    assert.equal(SCHEMA_VERSIONS["game-snapshot"], 1);
    assert.ok(Object.values(SCHEMA_VERSIONS).every((version) => version === 1));
  });

  it("rejects missing and unsupported schema versions at the boundary", () => {
    const contract: ContractName = "platform-event";
    assert.deepEqual(checkSchemaVersion(contract, { schema_version: 1 }), { kind: "supported" });
    assert.deepEqual(checkSchemaVersion(contract, { schema_version: 2 }), { kind: "unsupported", received: 2, supported: 1 });
    assert.deepEqual(checkSchemaVersion(contract, {}), { kind: "missing" });
    assert.deepEqual(checkSchemaVersion(contract, null), { kind: "missing" });
  });

  it("parseContract only returns data that passed validation", () => {
    const result = parseContract(validators.validateStateSyncClientMessage, { schema_version: 1, message_type: "hello" });
    assert.equal(result.ok, true);
    const rejected = parseContract(validators.validateStateSyncClientMessage, { schema_version: 1, message_type: "command" });
    assert.equal(rejected.ok, false);
  });
});
