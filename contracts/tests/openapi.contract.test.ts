import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { describe, it } from "node:test";
import { loadSchemas, loadSharedSchemas } from "./contract-registry.ts";

const HTTP_METHODS = ["get", "put", "post", "delete", "patch"] as const;

interface ApiSpec {
  readonly file: string;
  readonly securityScheme: string;
  /** Operation không cần bearer token (đăng nhập/activate/refresh). */
  readonly unauthenticated: ReadonlySet<string>;
}

const SPECS: readonly ApiSpec[] = [
  { file: "cloud-core.v1.openapi.json", securityScheme: "deviceBearer", unauthenticated: new Set(["activateDevice", "refreshDeviceToken"]) },
  { file: "cloud-admin.v1.openapi.json", securityScheme: "userBearer", unauthenticated: new Set(["loginUser", "refreshUserToken"]) },
];

/** Schema cloud top-level phải được ít nhất một OpenAPI dùng; schema local (game/overlay) thì không. */
const CLOUD_MESSAGE_SCHEMAS = [
  "account-entitlements-response",
  "activation-code-response",
  "catalog-asset-response",
  "catalog-category-list-response",
  "catalog-category-response",
  "catalog-category-write-request",
  "catalog-game-pack-list-response",
  "catalog-game-pack-preview-response",
  "catalog-game-pack-response",
  "catalog-game-pack-write-request",
  "catalog-publish-request",
  "catalog-published-version-list-response",
  "catalog-published-version-response",
  "catalog-question-list-response",
  "catalog-question-response",
  "catalog-question-write-request",
  "cloud-api-error",
  "content-package-manifest",
  "device-activation-request",
  "device-list-response",
  "device-token-response",
  "entitlement-grant-request",
  "entitlement-snapshot",
  "session-report-response",
  "session-summary",
  "session-summary-receipt",
  "subscription-write-request",
  "sync-changes",
  "token-refresh-request",
  "user-login-request",
  "user-token-refresh-request",
  "user-token-response",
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

interface Operation {
  readonly path: string;
  readonly method: string;
  readonly definition: JsonObject;
}

class LoadedSpec {
  readonly spec: ApiSpec;
  readonly path: string;
  readonly document: JsonObject;
  readonly operations: readonly Operation[];

  constructor(spec: ApiSpec) {
    this.spec = spec;
    this.path = fileURLToPath(new URL(`../openapi/${spec.file}`, import.meta.url));
    this.document = JSON.parse(readFileSync(this.path, "utf8")) as JsonObject;
    this.operations = Object.entries(this.document.paths as JsonObject).flatMap(([path, item]) =>
      HTTP_METHODS.flatMap((method) => {
        const definition = (item as JsonObject)[method];
        return isObject(definition) ? [{ path, method, definition }] : [];
      }),
    );
  }

  resolveLocalRef(ref: string): unknown {
    assert.ok(ref.startsWith("#/"), `not a local ref: ${ref}`);
    return resolvePointer(this.document, ref.slice(1));
  }

  resolveResponse(response: unknown): JsonObject {
    const resolved = isObject(response) && typeof response.$ref === "string" ? this.resolveLocalRef(response.$ref) : response;
    assert.ok(isObject(resolved), "response must resolve to an object");
    return resolved;
  }

  declaredErrorCodes(): string[] {
    return this.operations.flatMap(({ definition }) =>
      Object.values(definition.responses as JsonObject).flatMap((response) => {
        const codes = this.resolveResponse(response)["x-error-codes"];
        return Array.isArray(codes) ? (codes as string[]) : [];
      }),
    );
  }
}

const loaded = SPECS.map((spec) => new LoadedSpec(spec));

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

for (const api of loaded) {
  describe(`OpenAPI ${api.spec.file}`, () => {
    it("is OpenAPI 3.1 using JSON Schema 2020-12", () => {
      assert.equal(api.document.openapi, "3.1.0");
      assert.equal(api.document.jsonSchemaDialect, "https://json-schema.org/draft/2020-12/schema");
    });

    it("has unique operationIds", () => {
      const ids = api.operations.map((operation) => operation.definition.operationId);
      assert.ok(ids.every((id) => typeof id === "string"));
      assert.equal(new Set(ids).size, ids.length);
    });

    it("resolves every $ref to an existing schema file or local component", () => {
      const sharedIds = new Set(loadSharedSchemas().map((schema) => schema.fileName));
      for (const ref of collectRefs(api.document)) {
        if (ref.startsWith("#/")) {
          assert.ok(api.resolveLocalRef(ref) !== undefined, `unresolved local ref ${ref}`);
          continue;
        }
        const [filePart = "", pointer] = ref.split("#");
        const target = resolve(dirname(api.path), filePart);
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

    it("requires bearer auth except for explicitly unauthenticated operations", () => {
      for (const { definition } of api.operations) {
        const id = definition.operationId as string;
        if (api.spec.unauthenticated.has(id)) {
          assert.deepEqual(definition.security, [], `${id} must opt out of auth explicitly`);
        } else {
          assert.equal(definition.security, undefined, `${id} must inherit global ${api.spec.securityScheme} security`);
        }
      }
      assert.deepEqual(api.document.security, [{ [api.spec.securityScheme]: [] }]);
    });

    it("returns cloud-api-error with declared codes for every error response", () => {
      const categories = errorCodeCategories();
      for (const { definition } of api.operations) {
        for (const [status, rawResponse] of Object.entries(definition.responses as JsonObject)) {
          if (Number(status) < 400) continue;
          const label = `${definition.operationId as string} ${status}`;
          const response = api.resolveResponse(rawResponse);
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
  });
}

describe("OpenAPI coverage across all cloud APIs", () => {
  it("references every cloud message schema", () => {
    const referencedFiles = new Set(loaded.flatMap((api) => collectRefs(api.document)).map((ref) => ref.split("#")[0]?.split("/").at(-1)));
    const missing = CLOUD_MESSAGE_SCHEMAS.filter((name) => !referencedFiles.has(`${name}.v1.schema.json`));
    assert.deepEqual(missing, []);
  });

  it("documents every cloud error code on at least one response", () => {
    const declared = new Set(loaded.flatMap((api) => api.declaredErrorCodes()));
    const undocumented = [...errorCodeCategories().keys()].filter((code) => !declared.has(code));
    assert.deepEqual(undocumented, []);
  });
});
