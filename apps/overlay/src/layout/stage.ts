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

export interface SafeArea {
  readonly top: number;
  readonly bottom: number;
  readonly side: number;
}

const DEFAULT_PRESET: SafeAreaPreset = "tiktok";

function isPreset(value: string): value is SafeAreaPreset {
  return Object.hasOwn(SAFE_AREA_PRESETS, value);
}

/**
 * Vùng an toàn hợp nhất khi live đồng thời nhiều nền tảng (ADR 0055): `?safe_area=youtube,tiktok`
 * lấy cạnh lớn nhất của từng nền tảng, nên nội dung không bị UI của nền tảng nào che. Một tên
 * không hợp lệ làm cả giá trị rơi về preset mặc định, để lỗi gõ không lặng lẽ thu nhỏ vùng an toàn.
 */
export function resolveSafeArea(value: string | null): SafeArea {
  const names = value === null ? [] : value.split(",").map((name) => name.trim());
  if (names.length === 0 || names.length > 8 || !names.every(isPreset)) {
    return SAFE_AREA_PRESETS[DEFAULT_PRESET];
  }
  return names
    .map((name): SafeArea => SAFE_AREA_PRESETS[name])
    .reduce((combined, next): SafeArea => ({
      top: Math.max(combined.top, next.top),
      bottom: Math.max(combined.bottom, next.bottom),
      side: Math.max(combined.side, next.side),
    }));
}

/** Hệ số scale giữ tỉ lệ để canvas vừa khít viewport. */
export function stageScale(viewportWidth: number, viewportHeight: number): number {
  if (viewportWidth <= 0 || viewportHeight <= 0) return 1;
  return Math.min(viewportWidth / STAGE_WIDTH, viewportHeight / STAGE_HEIGHT);
}
