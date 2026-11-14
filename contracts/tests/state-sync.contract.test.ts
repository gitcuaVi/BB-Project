import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { describe, it } from "node:test";
import { compileSchema, loadSchemas } from "./contract-registry.ts";
import { decideSyncAction, type StreamMessage, type SyncCursor } from "./state-sync-rules.ts";

const SCENARIO_DIR = fileURLToPath(new URL("../fixtures/scenarios/state-sync", import.meta.url));

interface ScenarioStep {
  readonly message: StreamMessage;
  readonly expected_action: string;
  readonly expected_resync_reason?: string;
}

interface Scenario {
  readonly scenario_version: number;
  readonly description: string;
  readonly steps: readonly ScenarioStep[];
}

function schemaValidator(name: string) {
  const schema = loadSchemas().find((candidate) => candidate.name === name);
  assert.ok(schema, `${name} schema must exist`);
  return compileSchema(schema);
}

const validators = {
  snapshot: schemaValidator("game-snapshot"),
  delta: schemaValidator("overlay-delta"),
} as const;

const scenarioFiles = readdirSync(SCENARIO_DIR).filter((fileName) => fileName.endsWith(".json"));

describe("state-sync scenarios", () => {
  it("has scenario fixtures", () => {
    assert.ok(scenarioFiles.length > 0);
  });

  for (const fileName of scenarioFiles) {
    const scenario = JSON.parse(readFileSync(join(SCENARIO_DIR, fileName), "utf8")) as Scenario;

    describe(fileName, () => {
      it("has scenario metadata", () => {
        assert.equal(scenario.scenario_version, 1);
        assert.ok(scenario.description.length > 0);
        assert.ok(scenario.steps.length > 0);
      });

      it("contains only schema-valid messages", () => {
        scenario.steps.forEach((step, index) => {
          const validate = validators[step.message.message_type];
          assert.ok(validate, `step ${index}: unknown message_type`);
          assert.equal(validate(step.message), true, `step ${index}: ${JSON.stringify(validate.errors)}`);
        });
      });

      it("matches the reference sync decisions", () => {
        let cursor: SyncCursor | null = null;
        scenario.steps.forEach((step, index) => {
          const decision = decideSyncAction(cursor, step.message);
          assert.equal(decision.action, step.expected_action, `step ${index}`);
          assert.equal(decision.resyncReason, step.expected_resync_reason, `step ${index} resync reason`);
          cursor = decision.cursor;
        });
      });
    });
  }
});
