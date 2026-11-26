import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { it } from "node:test";
import { loadSchemas, loadFixtures } from "./contract-registry.ts";

it("voice mute fixtures cover every receipt outcome and stable error code", () => {
  const schema = loadSchemas().find((schema) => schema.name === "voice-mute-result");
  assert.ok(schema);
  const properties = schema.document.properties as Record<string, { enum: string[] }>;
  const messages = loadFixtures("voice-mute-result").filter((fixture) => fixture.folder === "valid").map((fixture) => fixture.message as Record<string, unknown>);
  for (const outcome of properties.outcome?.enum ?? []) assert.ok(messages.some((message) => message.outcome === outcome));
  for (const error of properties.error_code?.enum ?? []) assert.ok(messages.some((message) => message.error_code === error));
});
it("voice mute OpenAPI is header-authenticated control-only with bounded commands", () => {
  const spec = JSON.parse(readFileSync(new URL("../openapi/local-voice-mute.v1.openapi.json", import.meta.url), "utf8")) as {
    security: unknown;
    paths: Record<string, Record<string, { "x-role": string; "x-max-body-bytes"?: number; responses: Record<string, unknown> }>>;
  };
  assert.deepEqual(spec.security, [{ localBearer: [] }]);
  const path = spec.paths["/control/voice-mute"];
  assert.ok(path?.get && path.post);
  assert.equal(path.get["x-role"], "control");
  assert.equal(path.post["x-role"], "control");
  assert.equal(path.post["x-max-body-bytes"], 4096);
  for (const status of ["200", "400", "401", "403", "413", "415", "503"]) assert.ok(path.post.responses[status]);
});
