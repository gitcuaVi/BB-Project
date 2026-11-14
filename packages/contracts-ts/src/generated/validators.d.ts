// Sinh bởi packages/contracts-ts/scripts/generate.mjs từ contracts/json-schema. Không sửa tay.
export interface GeneratedValidator {
  (data: unknown): boolean;
  errors?: readonly { readonly instancePath: string; readonly message?: string }[] | null;
}

export { validateCloudApiError } from "./validators/cloud-api-error.js";
export { validateContentPackageManifest } from "./validators/content-package-manifest.js";
export { validateDeviceActivationRequest } from "./validators/device-activation-request.js";
export { validateDeviceTokenResponse } from "./validators/device-token-response.js";
export { validateGameCommandResult } from "./validators/game-command-result.js";
export { validateGameCommand } from "./validators/game-command.js";
export { validateGamePackContent } from "./validators/game-pack-content.js";
export { validateGameSnapshot } from "./validators/game-snapshot.js";
export { validateOverlayDelta } from "./validators/overlay-delta.js";
export { validatePlatformEvent } from "./validators/platform-event.js";
export { validateSessionSummaryReceipt } from "./validators/session-summary-receipt.js";
export { validateSessionSummary } from "./validators/session-summary.js";
export { validateStateSyncClientMessage } from "./validators/state-sync-client-message.js";
export { validateSyncChanges } from "./validators/sync-changes.js";
export { validateTokenRefreshRequest } from "./validators/token-refresh-request.js";
