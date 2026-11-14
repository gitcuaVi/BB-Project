// Khai báo kiểu cho validators.generated.js (sinh bởi scripts/generate-validators.mjs).
export interface GeneratedValidator {
  (data: unknown): boolean;
  errors?: readonly { readonly instancePath: string; readonly message?: string }[] | null;
}

export declare const validateGameSnapshot: GeneratedValidator;
export declare const validateOverlayDelta: GeneratedValidator;
export declare const validateStateSyncClientMessage: GeneratedValidator;
