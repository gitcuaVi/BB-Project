/** Canvas thiết kế 9:16; Overlay co giãn đồng đều theo Browser Source (1080×1920, 720×1280...). */
export const STAGE_WIDTH = 1080;
export const STAGE_HEIGHT = 1920;

/**
 * Vùng an toàn (px trên canvas 1080×1920) để nội dung quan trọng không bị UI của nền tảng che:
 * TikTok LIVE có thanh tiêu đề/người xem ở trên, ô chat và nút ở dưới.
 */
export const SAFE_AREA_PRESETS = {
  tiktok: { top: 240, bottom: 420, side: 48 },
  youtube: { top: 120, bottom: 240, side: 48 },
  none: { top: 48, bottom: 48, side: 48 },
} as const;

export type SafeAreaPreset = keyof typeof SAFE_AREA_PRESETS;

export function parseSafeAreaPreset(value: string | null): SafeAreaPreset {
  return value === "youtube" || value === "none" || value === "tiktok" ? value : "tiktok";
}

/** Hệ số scale giữ tỉ lệ để canvas vừa khít viewport. */
export function stageScale(viewportWidth: number, viewportHeight: number): number {
  if (viewportWidth <= 0 || viewportHeight <= 0) return 1;
  return Math.min(viewportWidth / STAGE_WIDTH, viewportHeight / STAGE_HEIGHT);
}
