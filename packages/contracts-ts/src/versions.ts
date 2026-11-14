/**
 * Helper tương thích version (docs/architecture/CONTRACT_RULES.md): mọi message top-level có
 * `schema_version` = major version. Message khác major phải bị từ chối tại boundary, không đoán.
 */
import { type ContractName, SCHEMA_VERSIONS } from "./generated/schema-versions.ts";

export type VersionCheck =
  | { readonly kind: "supported" }
  | { readonly kind: "missing" }
  | { readonly kind: "unsupported"; readonly received: number; readonly supported: number };

export function supportedMajorVersion(contract: ContractName): number {
  return SCHEMA_VERSIONS[contract];
}

/** Đọc `schema_version` mà không tin cấu trúc còn lại của message. */
export function checkSchemaVersion(contract: ContractName, message: unknown): VersionCheck {
  const version = typeof message === "object" && message !== null ? (message as { schema_version?: unknown }).schema_version : undefined;
  if (typeof version !== "number" || !Number.isInteger(version)) return { kind: "missing" };
  const supported = SCHEMA_VERSIONS[contract];
  return version === supported ? { kind: "supported" } : { kind: "unsupported", received: version, supported };
}
