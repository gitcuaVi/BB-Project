// Sinh bởi packages/contracts-ts/scripts/generate.mjs từ contracts/json-schema. Không sửa tay.
/** Major version (`schema_version`) mà package này hiểu, theo tên schema. */
export const SCHEMA_VERSIONS = {
  "activation-code-response": 1,
  "cloud-api-error": 1,
  "content-package-manifest": 1,
  "device-activation-request": 1,
  "device-list-response": 1,
  "device-token-response": 1,
  "game-command-result": 1,
  "game-command": 1,
  "game-pack-content": 1,
  "game-snapshot": 1,
  "overlay-delta": 1,
  "platform-event": 1,
  "session-summary-receipt": 1,
  "session-summary": 1,
  "state-sync-client-message": 1,
  "sync-changes": 1,
  "token-refresh-request": 1,
  "user-login-request": 1,
  "user-token-refresh-request": 1,
  "user-token-response": 1,
} as const;

export type ContractName = keyof typeof SCHEMA_VERSIONS;
