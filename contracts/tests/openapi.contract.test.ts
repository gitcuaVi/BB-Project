import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { describe, it } from "node:test";
import { loadSchemas, loadSharedSchemas } from "./contract-registry.ts";

const OPENAPI_PATH = fileURLToPath(new URL("../openapi/cloud-core.v1.openapi.json", import.meta.url));
const OPENAPI_DIR = dirname(OPENAPI_PATH);
const HTTP_METHODS = ["get", "put", "post", "delete", "patch"] as const;
const UNAUTHENTICATED_OPERATIONS = new Set(["activateDevice", "refreshDeviceToken"]);

/** Cloud schema top-level phải được OpenAPI dùng; schema local (game/overlay) thì không. */
const CLOUD_MESSAGE_SCHEMAS = [
  "cloud-api-error",
  "content-package-manifest",
  "device-activation-request",
  "device-token-response",
  "session-summary",
  "session-summary-receipt",
  "sync-changes",
  "token-refresh-request",
] as const;

/** Category của error code → HTTP status được phép. */
const STATUSES_BY_CATEGORY: Readonly<Record<string, readonly string[]>> = {
  validation: ["400", "422"],
  unauthorized: ["401", "403"],
  not_found: ["404"],
  conflict: ["409", "410", "416"],
  unavailable: ["429", "503"],
  timeout: ["504"],
  internal: ["500"],
};

type JsonObject = Record<string, unknown>;

const document = JSON.parse(readFileSync(OPENAPI_PATH, "utf8")) as JsonObject;

function isObject(value: unknown): value is JsonObject {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function collectRefs(value: unknown, refs: string[] = []): string[] {
  if (Array.isArray(value)) {
    for (const member of value) collectRefs(member, refs);
  } else if (isObject(value)) {
    for (const [key, member] of Object.entries(value)) {
      if (key === "$ref" && typeof member === "string") refs.push(member);
      else collectRefs(member, refs);
    }
  }
  return refs;
}

function resolvePointer(root: unknown, pointer: string): unknown {
  return pointer
    .split("/")
    .slice(1)
    .map((segment) => segment.replaceAll("~1", "/").replaceAll("~0", "~"))
    .reduce<unknown>((node, segment) => (isObject(node) ? node[segment] : undefined), root);
}

function resolveLocalRef(ref: string): unknown {
  assert.ok(ref.startsWith("#/"), `not a local ref: ${ref}`);
  return resolvePointer(document, ref.slice(1));
}

function resolveResponse(response: unknown): JsonObject {
  const resolved = isObject(response) && typeof response.$ref === "string" ? resolveLocalRef(response.$ref) : response;
  assert.ok(isObject(resolved), "response must resolve to an object");
  return resolved;
}

interface Operation {
  readonly path: string;
  readonly method: string;
  readonly definition: JsonObject;
}

const operations: Operation[] = Object.entries(document.paths as JsonObject).flatMap(([path, item]) =>
  HTTP_METHODS.flatMap((method) => {
    const definition = (item as JsonObject)[method];
    return isObject(definition) ? [{ path, method, definition }] : [];
  }),
);

function errorCodeCategories(): Map<string, string> {
  const errorSchema = loadSchemas().find((schema) => schema.name === "cloud-api-error");
  assert.ok(errorSchema, "cloud-api-error schema must exist");
  const branches = resolvePointer(errorSchema.document, "/$defs/cloud_error/oneOf") as JsonObject[];
  const categories = new Map<string, string>();
  for (const branch of branches) {
    const properties = branch.properties as { category: { const: string }; code: { enum: string[] } };
    for (const code of properties.code.enum) categories.set(code, properties.category.const);
  }
  return categories;
}

describe("cloud-core OpenAPI v1", () => {
  it("is OpenAPI 3.1 using JSON Schema 2020-12", () => {
    assert.equal(document.openapi, "3.1.0");
    assert.equal(document.jsonSchemaDialect, "https://json-schema.org/draft/2020-12/schema");
  });

  it("has unique operationIds", () => {
    const ids = operations.map((operation) => operation.definition.operationId);
    assert.ok(ids.every((id) => typeof id === "string"));
    assert.equal(new Set(ids).size, ids.length);
  });

  it("resolves every $ref to an existing schema file or local component", () => {
    const sharedIds = new Set(loadSharedSchemas().map((schema) => schema.fileName));
    for (const ref of collectRefs(document)) {
      if (ref.startsWith("#/")) {
        assert.ok(resolveLocalRef(ref) !== undefined, `unresolved local ref ${ref}`);
        continue;
      }
      const [filePart = "", pointer] = ref.split("#");
      const target = resolve(OPENAPI_DIR, filePart);
      assert.ok(existsSync(target), `missing schema file for ${ref}`);
      if (pointer !== undefined) {
        const schemaDocument = JSON.parse(readFileSync(target, "utf8")) as unknown;
        assert.ok(resolvePointer(schemaDocument, pointer) !== undefined, `unresolved pointer ${ref}`);
      }
      if (filePart.includes("/shared/")) {
        assert.ok(sharedIds.has(filePart.split("/").at(-1) ?? ""), `unknown shared schema ${ref}`);
      }
    }
  });

  it("references every cloud message schema", () => {
    const referencedFiles = new Set(collectRefs(document).map((ref) => ref.split("#")[0]?.split("/").at(-1)));
    const missing = CLOUD_MESSAGE_SCHEMAS.filter((name) => !referencedFiles.has(`${name}.v1.schema.json`));
    assert.deepEqual(missing, []);
  });

  it("requires bearer auth except for activation and refresh", () => {
    for (const { definition } of operations) {
      const id = definition.operationId as string;
      if (UNAUTHENTICATED_OPERATIONS.has(id)) {
        assert.deepEqual(definition.security, [], `${id} must opt out of auth explicitly`);
      } else {
        assert.equal(definition.security, undefined, `${id} must inherit global deviceBearer security`);
      }
    }
    assert.deepEqual(document.security, [{ deviceBearer: [] }]);
  });

  it("returns cloud-api-error with declared codes for every error response", () => {
    const categories = errorCodeCategories();
    for (const { definition } of operations) {
      for (const [status, rawResponse] of Object.entries(definition.responses as JsonObject)) {
        if (Number(status) < 400) continue;
        const label = `${definition.operationId as string} ${status}`;
        const response = resolveResponse(rawResponse);
        const schemaRef = resolvePointer(response, "/content/application~1json/schema/$ref");
        assert.equal(schemaRef, "../json-schema/cloud-api-error.v1.schema.json", `${label} body`);

        const codes = response["x-error-codes"];
        assert.ok(Array.isArray(codes) && codes.length > 0, `${label} must declare x-error-codes`);
        for (const code of codes as string[]) {
          const category = categories.get(code);
          assert.ok(category, `${label}: unknown error code ${code}`);
          assert.ok(STATUSES_BY_CATEGORY[category]?.includes(status), `${label}: ${code} (${category}) must not use ${status}`);
        }
      }
    }
  });

  it("documents every cloud error code on at least one response", () => {
    const declared = new Set(
      operations.flatMap(({ definition }) =>
        Object.values(definition.responses as JsonObject).flatMap((response) => {
          const codes = resolveResponse(response)["x-error-codes"];
          return Array.isArray(codes) ? (codes as string[]) : [];
        }),
      ),
    );
    const undocumented = [...errorCodeCategories().keys()].filter((code) => !declared.has(code));
    assert.deepEqual(undocumented, []);
  });
});
