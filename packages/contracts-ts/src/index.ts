/**
 * @live-quiz-studio/contracts-ts: types + validator runtime sinh từ contracts/json-schema.
 *
 * Quy tắc dùng: dữ liệu ngoài process (WebSocket, HTTP, file) phải qua `parseContract` (hoặc
 * validator tương ứng) trước khi được dùng như type. Types chỉ mô tả hình dạng; một số ràng buộc
 * điều kiện (ví dụ `result` chỉ có ở announcing) chỉ được bảo đảm bởi validator.
 */
export type * from "./generated/types.ts";
export { SCHEMA_VERSIONS, type ContractName } from "./generated/schema-versions.ts";
export * from "./generated/validators.js";
export { checkSchemaVersion, supportedMajorVersion, type VersionCheck } from "./versions.ts";
export { parseContract, type ContractParseResult } from "./parse.ts";
