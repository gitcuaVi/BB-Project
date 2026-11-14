import { readdirSync, readFileSync } from "node:fs";
import { basename, join } from "node:path";
import { fileURLToPath } from "node:url";
import { Ajv2020, type ValidateFunction } from "ajv/dist/2020.js";
import formatsModule from "ajv-formats";

const CONTRACTS_ROOT = fileURLToPath(new URL("..", import.meta.url));
const SCHEMA_DIR = join(CONTRACTS_ROOT, "json-schema");
const SHARED_SCHEMA_DIR = join(SCHEMA_DIR, "shared");
const FIXTURE_DIR = join(CONTRACTS_ROOT, "fixtures");
const SCHEMA_FILE_PATTERN = /^(?<name>[a-z0-9-]+)\.v(?<major>\d+)\.schema\.json$/;

export interface ContractSchema {
  readonly name: string;
  readonly majorVersion: number;
  readonly fileName: string;
  readonly document: Record<string, unknown>;
}

export interface ContractFixture {
  readonly schemaName: string;
  readonly fileName: string;
  readonly folder: "valid" | "invalid";
  readonly fixtureVersion: unknown;
  readonly description: unknown;
  readonly isExpectedValid: unknown;
  readonly message: unknown;
}

function readJson(path: string): unknown {
  try {
    return JSON.parse(readFileSync(path, "utf8"));
  } catch (cause) {
    throw new Error(`Cannot parse JSON file ${path}`, { cause });
  }
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

/** Top-level message schemas; each must have fixtures. */
export function loadSchemas(): ContractSchema[] {
  return loadSchemaDirectory(SCHEMA_DIR);
}

/** Definition-only schemas referenced by $ref from message schemas; no fixtures. */
export function loadSharedSchemas(): ContractSchema[] {
  return loadSchemaDirectory(SHARED_SCHEMA_DIR);
}

function loadSchemaDirectory(dir: string): ContractSchema[] {
  return readdirSync(dir)
    .filter((fileName) => fileName.endsWith(".json"))
    .map((fileName) => {
      const match = SCHEMA_FILE_PATTERN.exec(fileName);
      if (!match?.groups?.name || !match.groups.major) {
        throw new Error(`Schema file name must be <name>.v<major>.schema.json: ${fileName}`);
      }
      const document = readJson(join(dir, fileName));
      if (!isRecord(document)) {
        throw new Error(`Schema root must be an object: ${fileName}`);
      }
      return {
        name: match.groups.name,
        majorVersion: Number(match.groups.major),
        fileName,
        document,
      };
    });
}

export function loadFixtures(schemaName: string): ContractFixture[] {
  const folders = ["valid", "invalid"] as const;
  return folders.flatMap((folder) => {
    const dir = join(FIXTURE_DIR, schemaName, folder);
    let fileNames: string[];
    try {
      fileNames = readdirSync(dir).filter((fileName) => fileName.endsWith(".json"));
    } catch (cause) {
      throw new Error(`Missing fixture folder ${dir}`, { cause });
    }
    return fileNames.map((fileName) => {
      const raw = readJson(join(dir, fileName));
      if (!isRecord(raw)) {
        throw new Error(`Fixture root must be an object: ${schemaName}/${folder}/${fileName}`);
      }
      return {
        schemaName,
        fileName: basename(fileName),
        folder,
        fixtureVersion: raw.fixture_version,
        description: raw.description,
        isExpectedValid: raw.expected_valid,
        message: raw.message,
      };
    });
  });
}

export function compileSchema(schema: ContractSchema): ValidateFunction {
  const ajv = new Ajv2020({ strict: true, allErrors: true });
  formatsModule.default(ajv);
  for (const shared of loadSharedSchemas()) {
    ajv.addSchema(shared.document);
  }
  // Schema top-level có thể $ref sang schema top-level khác bằng URN (ví dụ list → item).
  for (const other of loadSchemas()) {
    if (other.fileName !== schema.fileName) ajv.addSchema(other.document);
  }
  return ajv.compile(schema.document);
}
