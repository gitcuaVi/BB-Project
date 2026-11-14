/** Nạp fixture từ contracts/ (nguồn thật) qua import.meta.glob của Vite. */

export interface ContractFixture {
  readonly fixture_version: number;
  readonly description: string;
  readonly expected_valid: boolean;
  readonly message: unknown;
}

export interface SyncScenarioStep {
  readonly message: unknown;
  readonly expected_action: string;
  readonly expected_resync_reason?: string;
}

export interface SyncScenario {
  readonly scenario_version: number;
  readonly description: string;
  readonly steps: readonly SyncScenarioStep[];
}

type Loaded<T> = readonly (readonly [string, T])[];

function entries<T>(modules: Record<string, unknown>): Loaded<T> {
  const loaded = Object.entries(modules).map(([path, module]) => [path.split("/").slice(-2).join("/"), module as T] as const);
  if (loaded.length === 0) throw new Error("no fixtures matched");
  return loaded;
}

const snapshotModules = import.meta.glob("../../../contracts/fixtures/game-snapshot/*/*.json", { eager: true, import: "default" });
const deltaModules = import.meta.glob("../../../contracts/fixtures/overlay-delta/*/*.json", { eager: true, import: "default" });
const clientModules = import.meta.glob("../../../contracts/fixtures/state-sync-client-message/*/*.json", { eager: true, import: "default" });
const scenarioModules = import.meta.glob("../../../contracts/fixtures/scenarios/state-sync/*.json", { eager: true, import: "default" });

export const snapshotFixtures = entries<ContractFixture>(snapshotModules);
export const deltaFixtures = entries<ContractFixture>(deltaModules);
export const clientMessageFixtures = entries<ContractFixture>(clientModules);
export const syncScenarios = entries<SyncScenario>(scenarioModules);

export function validSnapshot(name: string): unknown {
  const found = snapshotFixtures.find(([path]) => path === `valid/${name}.json`);
  if (found === undefined) throw new Error(`missing snapshot fixture ${name}`);
  return found[1].message;
}
