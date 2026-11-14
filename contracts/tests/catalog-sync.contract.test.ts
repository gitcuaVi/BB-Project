import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { describe, it } from "node:test";
import { applySyncPage, type CatalogState, type SyncChangesPage } from "./catalog-sync-rules.ts";
import { compileSchema, loadSchemas } from "./contract-registry.ts";

const SCENARIO_DIR = fileURLToPath(new URL("../fixtures/scenarios/catalog-sync", import.meta.url));

interface SyncStep {
  readonly request_cursor: string | null;
  readonly response: SyncChangesPage;
  readonly client_action: "commit" | "interrupt_before_commit";
  readonly expected_state_after: CatalogState;
}

interface SyncScenario {
  readonly scenario_version: number;
  readonly description: string;
  readonly initial_state: CatalogState;
  readonly steps: readonly SyncStep[];
}

const syncSchema = loadSchemas().find((candidate) => candidate.name === "sync-changes");
assert.ok(syncSchema, "sync-changes schema must exist");
const validateSyncChanges = compileSchema(syncSchema);

const scenarioFiles = readdirSync(SCENARIO_DIR).filter((fileName) => fileName.endsWith(".json"));

function loadScenario(fileName: string): SyncScenario {
  return JSON.parse(readFileSync(join(SCENARIO_DIR, fileName), "utf8")) as SyncScenario;
}

describe("catalog-sync scenarios", () => {
  it("has scenario fixtures", () => {
    assert.ok(scenarioFiles.length > 0);
  });

  for (const fileName of scenarioFiles) {
    const scenario = loadScenario(fileName);

    describe(fileName, () => {
      it("has scenario metadata", () => {
        assert.equal(scenario.scenario_version, 1);
        assert.ok(scenario.description.length > 0);
      });

      it("contains only schema-valid pages", () => {
        for (const [index, step] of scenario.steps.entries()) {
          assert.ok(validateSyncChanges(step.response), `step ${index}: ${JSON.stringify(validateSyncChanges.errors)}`);
        }
      });

      it("resumes from the last committed cursor and reaches the expected catalog", () => {
        let state = scenario.initial_state;
        for (const [index, step] of scenario.steps.entries()) {
          assert.equal(step.request_cursor, state.cursor, `step ${index} must request the last committed cursor`);
          const next = applySyncPage(state, step.response);
          if (step.client_action === "commit") {
            state = next;
          }
          assert.deepEqual(state, step.expected_state_after, `step ${index}`);
        }
      });

      it("applies every page idempotently", () => {
        let state = scenario.initial_state;
        for (const step of scenario.steps) {
          const once = applySyncPage(state, step.response);
          assert.deepEqual(applySyncPage(once, step.response), once);
          state = once;
        }
      });
    });
  }
});
