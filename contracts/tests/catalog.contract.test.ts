import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { loadFixtures, loadSchemas } from "./contract-registry.ts";

function document(name: string): Record<string, any> {
  const schema = loadSchemas().find((candidate) => candidate.name === name);
  assert.ok(schema, `${name} schema must exist`);
  return schema.document as Record<string, any>;
}

const CONTENT_ID = "urn:live-quiz-studio:contracts:game-pack-content:v1";

/** Đổi `#/$defs/x` của game-pack-content thành URN tuyệt đối để so với bản đã dẫn xuất. */
function absolutize(node: unknown): unknown {
  if (Array.isArray(node)) return node.map(absolutize);
  if (node !== null && typeof node === "object") {
    return Object.fromEntries(
      Object.entries(node).map(([key, value]) => [
        key,
        key === "$ref" && typeof value === "string" && value.startsWith("#/$defs/") ? `${CONTENT_ID}${value}` : absolutize(value),
      ]),
    );
  }
  return node;
}

describe("catalog authoring contract", () => {
  it("question write body is exactly game-pack-content question without question_id", () => {
    const stored = structuredClone(document("game-pack-content").$defs.question);
    delete stored.properties.question_id;
    stored.required = stored.required.filter((field: string) => field !== "question_id");
    const written = structuredClone(document("catalog-question-write-request").$defs.question_body);
    delete stored.description;
    delete written.description;
    assert.deepEqual(written, absolutize(stored), "authoring and package question definitions drifted apart");
  });

  it("stored catalog questions use the package definition directly", () => {
    const entry = document("catalog-question-response").$defs.entry;
    assert.equal(entry.properties.question.$ref, `${CONTENT_ID}#/$defs/question`);
  });

  it("published version metadata repeats its manifest exactly", () => {
    const shared = ["package_id", "game_pack_id", "game_pack_version", "published_at", "minimum_studio_version", "question_count", "total_size_bytes"];
    const valid = loadFixtures("catalog-published-version-response").filter((fixture) => fixture.folder === "valid");
    assert.ok(valid.length > 0);
    for (const fixture of valid) {
      const { published_version: version, manifest } = fixture.message as { published_version: Record<string, unknown>; manifest: Record<string, unknown> };
      for (const field of shared) {
        assert.deepEqual(version[field], manifest[field], `${fixture.fileName}: ${field}`);
      }
    }
  });

  it("published version list reuses the single version definition", () => {
    const items = document("catalog-published-version-list-response").properties.versions.items;
    assert.equal(items.$ref, "urn:live-quiz-studio:contracts:catalog-published-version-response:v1#/$defs/published_version");
  });
});
