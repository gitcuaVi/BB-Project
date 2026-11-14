/**
 * So hai bản của cùng một JSON Schema và liệt kê thay đổi phá vỡ consumer/producer hiện có
 * (docs/architecture/CONTRACT_RULES.md, mục Versioning). Bảo thủ: thay đổi không chứng minh
 * được là tương thích thì coi là breaking.
 *
 * Tương thích: thêm property optional, thêm giá trị enum (consumer phải xử lý unknown),
 * nới giới hạn (min giảm, max tăng), sửa description/title/examples.
 */

type Json = null | boolean | number | string | Json[] | { [key: string]: Json };
type JsonObject = { [key: string]: Json };

export interface BreakingChange {
  readonly path: string;
  readonly reason: string;
}

const ANNOTATION_KEYS = new Set(["description", "title", "examples", "$comment", "default"]);
/** Tăng giá trị = thu hẹp. */
const LOWER_BOUND_KEYS = new Set(["minLength", "minimum", "exclusiveMinimum", "minItems", "minProperties", "minContains"]);
/** Giảm giá trị = thu hẹp. */
const UPPER_BOUND_KEYS = new Set(["maxLength", "maximum", "exclusiveMaximum", "maxItems", "maxProperties", "maxContains"]);
const SUBSCHEMA_MAP_KEYS = new Set(["properties", "$defs", "patternProperties", "dependentSchemas"]);
const SUBSCHEMA_KEYS = new Set(["items", "contains", "not", "if", "then", "else", "additionalProperties", "propertyNames", "unevaluatedProperties", "unevaluatedItems"]);
const SUBSCHEMA_LIST_KEYS = new Set(["allOf", "anyOf", "oneOf", "prefixItems"]);

function isObject(value: Json | undefined): value is JsonObject {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function stableJson(value: Json | undefined): string {
  if (value === undefined) return "undefined";
  if (Array.isArray(value)) return `[${value.map(stableJson).join(",")}]`;
  if (isObject(value)) {
    return `{${Object.keys(value)
      .sort()
      .map((key) => `${JSON.stringify(key)}:${stableJson(value[key])}`)
      .join(",")}}`;
  }
  return JSON.stringify(value);
}

function asStringSet(value: Json | undefined): Set<string> {
  return new Set(Array.isArray(value) ? value.map((item) => stableJson(item)) : []);
}

function typeSet(value: Json | undefined): Set<string> | undefined {
  if (typeof value === "string") return new Set([value]);
  if (Array.isArray(value)) return new Set(value.filter((item): item is string => typeof item === "string"));
  return undefined;
}

function compareBound(key: string, before: Json | undefined, after: Json | undefined): string | undefined {
  if (before === after) return undefined;
  const isLower = LOWER_BOUND_KEYS.has(key);
  if (typeof after !== "number") {
    return after === undefined ? undefined : `${key} changed`;
  }
  if (typeof before !== "number") return `${key} added (${after})`;
  const isNarrowed = isLower ? after > before : after < before;
  return isNarrowed ? `${key} narrowed ${before} → ${after}` : undefined;
}

export function findBreakingChanges(before: Json, after: Json, path = "#"): BreakingChange[] {
  const changes: BreakingChange[] = [];
  const report = (reason: string, at = path) => changes.push({ path: at, reason });

  if (typeof before === "boolean" || typeof after === "boolean") {
    if (before !== after && before !== false && after !== true) report(`boolean schema changed ${String(before)} → ${String(after)}`);
    return changes;
  }
  if (!isObject(before) || !isObject(after)) {
    if (stableJson(before) !== stableJson(after)) report("schema changed");
    return changes;
  }

  const keys = new Set([...Object.keys(before), ...Object.keys(after)]);
  for (const key of keys) {
    const previous = before[key];
    const next = after[key];
    if (ANNOTATION_KEYS.has(key) || stableJson(previous) === stableJson(next)) continue;

    if (key === "required") {
      const added = [...asStringSet(next)].filter((item) => !asStringSet(previous).has(item));
      if (added.length > 0) report(`required added: ${added.join(", ")}`);
    } else if (key === "enum") {
      const removed = [...asStringSet(previous)].filter((item) => !asStringSet(next).has(item));
      if (next !== undefined && previous === undefined) report("enum added");
      else if (removed.length > 0) report(`enum values removed: ${removed.join(", ")}`);
    } else if (key === "type") {
      const previousTypes = typeSet(previous);
      const nextTypes = typeSet(next);
      if (nextTypes !== undefined && (previousTypes === undefined || [...previousTypes].some((type) => !nextTypes.has(type)))) {
        report(`type narrowed ${stableJson(previous)} → ${stableJson(next)}`);
      }
    } else if (LOWER_BOUND_KEYS.has(key) || UPPER_BOUND_KEYS.has(key)) {
      const reason = compareBound(key, previous, next);
      if (reason !== undefined) report(reason);
    } else if (SUBSCHEMA_MAP_KEYS.has(key)) {
      const previousMap = isObject(previous) ? previous : {};
      const nextMap = isObject(next) ? next : {};
      for (const name of Object.keys(previousMap)) {
        const childPath = `${path}/${key}/${name}`;
        const nextChild = nextMap[name];
        if (nextChild === undefined) {
          // `$defs` có thể được schema khác tham chiếu qua URN, nên xóa luôn là breaking.
          report(`${key === "properties" ? "property" : `${key} entry`} removed`, childPath);
        } else {
          changes.push(...findBreakingChanges(previousMap[name] as Json, nextChild, childPath));
        }
      }
      if (key === "patternProperties") {
        for (const name of Object.keys(nextMap)) {
          if (!(name in previousMap)) report("patternProperties entry added", `${path}/${key}/${name}`);
        }
      }
    } else if (SUBSCHEMA_KEYS.has(key)) {
      if (previous === undefined) {
        // Thêm ràng buộc mới (ví dụ additionalProperties: false) là thu hẹp, trừ `true`.
        if (next !== true) report(`${key} added`, `${path}/${key}`);
      } else if (next === undefined) {
        if (key === "if" || key === "then" || key === "else") report(`${key} removed`, `${path}/${key}`);
      } else {
        changes.push(...findBreakingChanges(previous, next, `${path}/${key}`));
      }
    } else if (SUBSCHEMA_LIST_KEYS.has(key)) {
      const previousList = Array.isArray(previous) ? previous : [];
      const nextList = Array.isArray(next) ? next : [];
      if (previousList.length !== nextList.length) {
        report(`${key} changed from ${previousList.length} to ${nextList.length} subschemas`, `${path}/${key}`);
      } else {
        previousList.forEach((item, index) => changes.push(...findBreakingChanges(item, nextList[index] as Json, `${path}/${key}/${index}`)));
      }
    } else {
      // const, pattern, format, $ref, $id, contentEncoding... : mọi thay đổi đều có thể phá vỡ.
      report(`${key} changed ${stableJson(previous)} → ${stableJson(next)}`);
    }
  }
  return changes;
}
