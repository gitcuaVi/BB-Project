// Sinh bởi packages/contracts-ts/scripts/generate.mjs từ contracts/json-schema. Không sửa tay.
export interface GeneratedValidator {
  (data: unknown): boolean;
  errors?: readonly { readonly instancePath: string; readonly message?: string }[] | null;
}

export { validateAccountEntitlementsResponse } from "./validators/account-entitlements-response.js";
export { validateActivationCodeResponse } from "./validators/activation-code-response.js";
export { validateCatalogAssetResponse } from "./validators/catalog-asset-response.js";
export { validateCatalogCategoryListResponse } from "./validators/catalog-category-list-response.js";
export { validateCatalogCategoryResponse } from "./validators/catalog-category-response.js";
export { validateCatalogCategoryWriteRequest } from "./validators/catalog-category-write-request.js";
export { validateCatalogGamePackListResponse } from "./validators/catalog-game-pack-list-response.js";
export { validateCatalogGamePackPreviewResponse } from "./validators/catalog-game-pack-preview-response.js";
export { validateCatalogGamePackResponse } from "./validators/catalog-game-pack-response.js";
export { validateCatalogGamePackWriteRequest } from "./validators/catalog-game-pack-write-request.js";
export { validateCatalogPublishRequest } from "./validators/catalog-publish-request.js";
export { validateCatalogPublishedVersionListResponse } from "./validators/catalog-published-version-list-response.js";
export { validateCatalogPublishedVersionResponse } from "./validators/catalog-published-version-response.js";
export { validateCatalogQuestionListResponse } from "./validators/catalog-question-list-response.js";
export { validateCatalogQuestionResponse } from "./validators/catalog-question-response.js";
export { validateCatalogQuestionWriteRequest } from "./validators/catalog-question-write-request.js";
export { validateCloudApiError } from "./validators/cloud-api-error.js";
export { validateContentPackageManifest } from "./validators/content-package-manifest.js";
export { validateDeviceActivationRequest } from "./validators/device-activation-request.js";
export { validateDeviceListResponse } from "./validators/device-list-response.js";
export { validateDeviceTokenResponse } from "./validators/device-token-response.js";
export { validateEntitlementGrantRequest } from "./validators/entitlement-grant-request.js";
export { validateEntitlementSnapshot } from "./validators/entitlement-snapshot.js";
export { validateGameCommandResult } from "./validators/game-command-result.js";
export { validateGameCommand } from "./validators/game-command.js";
export { validateGamePackContent } from "./validators/game-pack-content.js";
export { validateGameSnapshot } from "./validators/game-snapshot.js";
export { validateOverlayDelta } from "./validators/overlay-delta.js";
export { validatePlatformEvent } from "./validators/platform-event.js";
export { validateSessionReportResponse } from "./validators/session-report-response.js";
export { validateSessionSummaryReceipt } from "./validators/session-summary-receipt.js";
export { validateSessionSummary } from "./validators/session-summary.js";
export { validateStateSyncClientMessage } from "./validators/state-sync-client-message.js";
export { validateSubscriptionWriteRequest } from "./validators/subscription-write-request.js";
export { validateSyncChanges } from "./validators/sync-changes.js";
export { validateTokenRefreshRequest } from "./validators/token-refresh-request.js";
export { validateUserLoginRequest } from "./validators/user-login-request.js";
export { validateUserTokenRefreshRequest } from "./validators/user-token-refresh-request.js";
export { validateUserTokenResponse } from "./validators/user-token-response.js";
export { validateVoiceAudioManifest } from "./validators/voice-audio-manifest.js";
export { validateVoicePlaybackAck } from "./validators/voice-playback-ack.js";
