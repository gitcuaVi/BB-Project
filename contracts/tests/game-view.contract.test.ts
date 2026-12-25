import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { loadSchemas, loadSharedSchemas } from "./contract-registry.ts";

const schemas = new Map([...loadSchemas(), ...loadSharedSchemas()].map((schema) => [schema.name, schema.document]));

function maxLengthAt(schemaName: string, pointer: string): number {
  const node = pointer.split("/").reduce<unknown>(
    (parent, key) => (parent as Readonly<Record<string, unknown>> | undefined)?.[key],
    schemas.get(schemaName),
  );
  const limit = (node as { readonly maxLength?: unknown } | undefined)?.maxLength;
  assert.ok(typeof limit === "number", `${schemaName} ${pointer} must limit its length`);
  return limit;
}

/**
 * Chữ do người soạn hoặc người xem nhập và chỗ Overlay hiện nguyên văn chữ đó. Local API chuyển thẳng,
 * còn Overlay bỏ cả message sai schema, nên view phải nhận được mọi độ dài mà nguồn cho phép.
 */
const SHOWN_TEXTS = [
  ["content-package-manifest", "properties/title", "$defs/session/properties/game_pack/properties/title"],
  ["game-pack-content", "$defs/question/properties/topic", "$defs/question/properties/topic"],
  ["game-pack-content", "$defs/question/properties/prompt", "$defs/question/properties/prompt"],
  ["game-pack-content", "$defs/question/properties/display_pattern", "$defs/question/properties/display_pattern"],
  [
    "game-pack-content",
    "$defs/question/properties/choices/items/properties/label",
    "$defs/question/properties/choices/items/properties/label",
  ],
  ["game-pack-content", "$defs/trimmed_text_answer", "$defs/round_result/properties/answer"],
  ["game-pack-content", "$defs/question/properties/explanation", "$defs/round_result/properties/explanation"],
  ["platform-event", "$defs/comment_content/properties/text", "$defs/comment/properties/text"],
  ["platform-event", "$defs/gift_content/properties/gift_name", "$defs/effect/properties/gift/properties/gift_name"],
] as const;

describe("game view limits", () => {
  for (const [sourceSchema, sourcePointer, viewPointer] of SHOWN_TEXTS) {
    it(`shows every ${sourceSchema} ${sourcePointer} in full`, () => {
      const sourceLimit = maxLengthAt(sourceSchema, sourcePointer);
      const viewLimit = maxLengthAt("game-view", viewPointer);
      assert.ok(viewLimit >= sourceLimit, `game-view ${viewPointer} allows ${viewLimit}, its source allows ${sourceLimit}`);
    });
  }
});
