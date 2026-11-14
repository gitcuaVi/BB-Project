import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { describe, it } from "node:test";
import { compileSchema, loadSchemas } from "./contract-registry.ts";
import { BUILT_IN_FREE, canUseGamePack, evaluateSnapshot, SessionEntitlements, type EntitlementDecision } from "./entitlement-rules.ts";

const SCENARIO_DIR = fileURLToPath(new URL("../fixtures/scenarios/entitlements", import.meta.url));
const HOUR = 3600 * 1000;

interface Scenario {
  readonly scenario_version: number;
  readonly description: string;
  readonly trusted_public_keys: Readonly<Record<string, string>>;
  readonly device_id: string;
  readonly issued_at: string;
  readonly premium_game_pack_id: string;
  readonly snapshot_text: string | null;
  readonly steps: readonly {
    readonly at_hours: number;
    readonly phase: "idle" | "session_start" | "during_session" | "session_end";
    readonly expected: { readonly source: string; readonly reason?: string; readonly plan: string; readonly max_platforms: number; readonly can_use_premium_pack: boolean };
  }[];
}

function schema(name: string) {
  const found = loadSchemas().find((candidate) => candidate.name === name);
  assert.ok(found, `${name} schema must exist`);
  return compileSchema(found);
}

const isValidSnapshot = schema("entitlement-snapshot");
const scenarioFiles = readdirSync(SCENARIO_DIR).filter((fileName) => fileName.endsWith(".json"));
const load = (fileName: string) => JSON.parse(readFileSync(join(SCENARIO_DIR, fileName), "utf8")) as Scenario;

describe("entitlement scenarios", () => {
  it("cover activation, grace, expiry, pinning and every rejection reason", () => {
    const reasons = new Set(scenarioFiles.flatMap((fileName) => load(fileName).steps.map((step) => step.expected.reason ?? "active")));
    for (const reason of ["active", "no_snapshot", "signature_key_unknown", "signature_invalid", "device_mismatch", "snapshot_from_future", "snapshot_expired"]) {
      assert.ok(reasons.has(reason), `no scenario covers ${reason}`);
    }
  });

  for (const fileName of scenarioFiles) {
    const scenario = load(fileName);
    describe(fileName, () => {
      it("has metadata and a schema-valid snapshot", () => {
        assert.equal(scenario.scenario_version, 1);
        assert.ok(scenario.description.length > 0);
        if (scenario.snapshot_text !== null) {
          assert.ok(isValidSnapshot(JSON.parse(scenario.snapshot_text)), JSON.stringify(isValidSnapshot.errors));
        }
      });

      it("applies the Studio rules step by step", () => {
        const session = new SessionEntitlements();
        for (const step of scenario.steps) {
          const latest = evaluateSnapshot(scenario.snapshot_text, {
            trustedPublicKeys: new Map(Object.entries(scenario.trusted_public_keys)),
            deviceId: scenario.device_id,
            now: new Date(Date.parse(scenario.issued_at) + step.at_hours * HOUR),
            isValidSnapshot: (value) => isValidSnapshot(value),
          });
          let effective: EntitlementDecision;
          if (step.phase === "session_start") effective = session.start(latest);
          else if (step.phase === "during_session") effective = session.current(latest);
          else {
            if (step.phase === "session_end") session.end();
            effective = latest;
          }
          const actual = {
            source: effective.source,
            ...(effective.reason === undefined ? {} : { reason: effective.reason }),
            plan: effective.plan,
            max_platforms: effective.capabilities.max_platforms,
            can_use_premium_pack: canUseGamePack(effective, scenario.premium_game_pack_id, "premium"),
          };
          assert.deepEqual(actual, step.expected, `${step.phase} at +${step.at_hours}h`);
        }
      });
    });
  }

  it("built-in Free matches the fallback in every signed snapshot", () => {
    for (const fileName of scenarioFiles) {
      const text = load(fileName).snapshot_text;
      if (text !== null) assert.deepEqual(JSON.parse(text).fallback_capabilities, BUILT_IN_FREE, fileName);
    }
  });

  it("free game packs never need an entitlement", () => {
    const decision = evaluateSnapshot(null, { trustedPublicKeys: new Map(), deviceId: "d", now: new Date(), isValidSnapshot: () => true });
    assert.ok(canUseGamePack(decision, "pack-free", "free"));
  });
});
