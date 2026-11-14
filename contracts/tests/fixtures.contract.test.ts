import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { compileSchema, loadFixtures, loadSchemas } from "./contract-registry.ts";

const schemas = loadSchemas();

describe("contract schemas", () => {
  it("discovers at least one schema", () => {
    assert.ok(schemas.length > 0);
  });

  for (const schema of schemas) {
    describe(schema.fileName, () => {
      it("requires schema_version pinned to the file major version", () => {
        const required = schema.document.required;
        assert.ok(Array.isArray(required) && required.includes("schema_version"));
        const properties = schema.document.properties as Record<string, { const?: unknown }>;
        assert.equal(properties.schema_version?.const, schema.majorVersion);
      });

      it("compiles in Ajv strict mode", () => {
        assert.doesNotThrow(() => compileSchema(schema));
      });

      it("has both valid and invalid fixtures", () => {
        const fixtures = loadFixtures(schema.name);
        assert.ok(fixtures.some((fixture) => fixture.folder === "valid"), "no valid fixture");
        assert.ok(fixtures.some((fixture) => fixture.folder === "invalid"), "no invalid fixture");
      });
    });
  }
});

describe("contract fixtures", () => {
  for (const schema of schemas) {
    const validate = compileSchema(schema);

    for (const fixture of loadFixtures(schema.name)) {
      const label = `${fixture.schemaName}/${fixture.folder}/${fixture.fileName}`;

      it(`${label} has fixture metadata matching its folder`, () => {
        assert.equal(fixture.fixtureVersion, 1);
        assert.equal(typeof fixture.description, "string");
        assert.ok((fixture.description as string).length > 0);
        assert.equal(fixture.isExpectedValid, fixture.folder === "valid");
      });

      it(`${label} validates as ${fixture.folder}`, () => {
        const isValid = validate(fixture.message);
        assert.equal(
          isValid,
          fixture.isExpectedValid,
          `unexpected result; ajv errors: ${JSON.stringify(validate.errors)}`,
        );
      });
    }
  }
});
