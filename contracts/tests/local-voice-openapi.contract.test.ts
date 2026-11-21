import assert from "node:assert/strict";
import { readFileSync, existsSync } from "node:fs";
import { describe, it } from "node:test";

interface ResponseSpec { readonly headers?: Readonly<Record<string, unknown>>; readonly content?: Readonly<Record<string, { readonly schema: Readonly<Record<string, unknown>> }>> }
interface Operation { readonly operationId: string; readonly parameters: readonly { readonly name: string; readonly required: boolean; readonly in: string }[]; readonly responses: Readonly<Record<string, ResponseSpec>>; readonly security?: unknown; readonly "x-role": string; readonly "x-max-body-bytes"?: number; readonly requestBody?: { readonly content: Readonly<Record<string, { readonly schema: { readonly $ref: string } }>> } }
const spec = JSON.parse(readFileSync(new URL("../openapi/local-voice.v1.openapi.json", import.meta.url), "utf8")) as { readonly openapi: string; readonly security: unknown; readonly paths: Readonly<Record<string, Readonly<Record<string, Operation>>>>; readonly components: { readonly securitySchemes: Readonly<Record<string, { readonly type: string; readonly scheme: string }>> } };

describe("local voice OpenAPI framing and authorization", () => {
  it("uses local bearer role/owner policy, never query credentials", () => {
    assert.equal(spec.openapi, "3.1.0");
    assert.deepEqual(spec.security, [{ localBearer: [] }]);
    assert.equal(spec.components.securitySchemes.localBearer?.scheme, "bearer");
    for (const methods of Object.values(spec.paths)) for (const operation of Object.values(methods)) {
      assert.equal(operation.security, undefined);
      assert.equal(operation["x-role"], "overlay");
      assert.ok(operation.parameters.every((parameter) => parameter.in === "path" && parameter.name === "job_key" && parameter.required));
    }
  });
  it("serves complete bounded WAV with headers and manifest schema references", () => {
    const audio = spec.paths["/voice/{job_key}"]?.get;
    assert.ok(audio);
    assert.equal(audio.responses["200"]?.content?.["audio/wav"]?.schema.format, "binary");
    assert.ok(audio.responses["200"]?.headers?.["Content-Length"]);
    for (const status of ["404", "409", "410", "503"]) assert.ok(audio.responses[status]);
    const manifest = spec.paths["/voice/{job_key}/manifest"]?.get?.responses["200"]?.content?.["application/json"]?.schema.$ref;
    assert.equal(manifest, "../json-schema/voice-audio-manifest.v1.schema.json");
    assert.ok(existsSync(new URL(`../openapi/${String(manifest)}`, import.meta.url)));
  });
  it("ACK has its own versioned schema, 4 KiB limit and no command/result body", () => {
    const ack = spec.paths["/voice/{job_key}/ack"]?.post;
    assert.ok(ack);
    assert.equal(ack["x-max-body-bytes"], 4096);
    assert.equal(ack.requestBody?.content["application/json"]?.schema.$ref, "../json-schema/voice-playback-ack.v1.schema.json");
    assert.ok(ack.responses["204"]);
    assert.equal(ack.responses["204"].content, undefined);
    assert.ok(ack.responses["413"]);
    assert.ok(ack.responses["415"]);
  });
});
