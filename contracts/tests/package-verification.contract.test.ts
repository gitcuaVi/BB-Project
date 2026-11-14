import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { describe, it } from "node:test";
import { canonicalizeJson } from "./canonical-json.ts";
import { compileSchema, loadSchemas } from "./contract-registry.ts";
import { compareSemanticVersions, verifyPackage, type PublishedChange } from "./package-verification-rules.ts";

const SCENARIO_DIR = fileURLToPath(new URL("../fixtures/scenarios/package-verification", import.meta.url));

interface VerificationScenario {
  readonly scenario_version: number;
  readonly description: string;
  readonly studio_version: string;
  readonly trusted_public_keys: Readonly<Record<string, string>>;
  readonly published_change: PublishedChange;
  readonly manifest_text: string;
  readonly files: readonly { readonly path: string; readonly content_base64: string }[];
  readonly expected_decision: "activate" | "reject";
  readonly expected_reason?: string;
}

function schemaValidator(name: string) {
  const schema = loadSchemas().find((candidate) => candidate.name === name);
  assert.ok(schema, `${name} schema must exist`);
  return compileSchema(schema);
}

const validators = {
  manifest: schemaValidator("content-package-manifest"),
  content: schemaValidator("game-pack-content"),
  syncChanges: schemaValidator("sync-changes"),
} as const;

function loadScenario(fileName: string): VerificationScenario {
  return JSON.parse(readFileSync(join(SCENARIO_DIR, fileName), "utf8")) as VerificationScenario;
}

const scenarioFiles = readdirSync(SCENARIO_DIR).filter((fileName) => fileName.endsWith(".json"));

describe("package-verification scenarios", () => {
  it("has an activating scenario and rejecting scenarios", () => {
    const decisions = new Set(scenarioFiles.map((fileName) => loadScenario(fileName).expected_decision));
    assert.deepEqual([...decisions].sort(), ["activate", "reject"]);
  });

  for (const fileName of scenarioFiles) {
    const scenario = loadScenario(fileName);

    describe(fileName, () => {
      it("has scenario metadata", () => {
        assert.equal(scenario.scenario_version, 1);
        assert.ok(scenario.description.length > 0);
        assert.equal(scenario.expected_reason === undefined, scenario.expected_decision === "activate");
      });

      it("carries a schema-valid published change", () => {
        const page = {
          schema_version: 1,
          next_cursor: "cursor-fixture",
          has_more: false,
          server_time: "2026-11-10T08:00:02.000Z",
          changes: [scenario.published_change],
        };
        assert.ok(validators.syncChanges(page), JSON.stringify(validators.syncChanges.errors));
      });

      it(`decides ${scenario.expected_reason ?? scenario.expected_decision}`, () => {
        const decision = verifyPackage(
          {
            manifestBytes: new TextEncoder().encode(scenario.manifest_text),
            files: new Map(scenario.files.map((file) => [file.path, Buffer.from(file.content_base64, "base64")])),
          },
          {
            publishedChange: scenario.published_change,
            trustedPublicKeys: new Map(Object.entries(scenario.trusted_public_keys)),
            studioVersion: scenario.studio_version,
            isValidManifest: (manifest) => validators.manifest(manifest),
            isValidContent: (content) => validators.content(content),
          },
        );
        const expected =
          scenario.expected_reason === undefined
            ? { decision: "activate" }
            : { decision: "reject", reason: scenario.expected_reason };
        assert.deepEqual(decision, expected);
      });
    });
  }
});

describe("canonical JSON (RFC 8785 subset)", () => {
  it("sorts keys by UTF-16 code unit and removes whitespace", () => {
    assert.equal(canonicalizeJson({ b: [1, true, null], a: "Đồ", A: { z: 0, y: "x" } }), '{"A":{"y":"x","z":0},"a":"Đồ","b":[1,true,null]}');
  });

  it("rejects non-integer numbers so all languages agree on number format", () => {
    assert.throws(() => canonicalizeJson({ ratio: 0.5 }));
  });
});

describe("semantic version comparison", () => {
  it("compares numerically, not lexically", () => {
    assert.equal(compareSemanticVersions("1.10.0", "1.9.9"), 1);
    assert.equal(compareSemanticVersions("1.0.0", "1.0.0"), 0);
    assert.equal(compareSemanticVersions("0.9.5", "1.0.0"), -1);
  });
});
