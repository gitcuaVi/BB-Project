# 07.01 — Overlay layout

- [x] Thiết lập canvas 9:16 và safe areas.
- [x] Tạo vùng header, question, timer, chat, leaderboard, gifts.
- [x] CSS variables cho theme.
- [x] Responsive 1080×1920 và 720×1280.
- [x] Font fallback hỗ trợ tiếng Việt.

## Nghiệm thu

- Nội dung quan trọng không bị TikTok UI che trên preset chuẩn.
- Text dài có truncate/wrap xác định.

## Kết quả

- Canvas cố định 1080×1920 (`src/layout/stage.ts`), scale đồng đều theo viewport. Test: 1080×1920 → 1, 720×1280 → 2/3.
- Safe area preset qua `?safe_area=`:
    - `tiktok` (mặc định): trên 240 px, dưới 420 px, hai bên 48 px.
    - `youtube`: 120 / 240 / 48 px.
    - `none`: 48 px mọi phía.
    - Toàn bộ nội dung nằm trong padding của safe area.
- Grid 6 vùng theo kế hoạch tổng mục 6.5: header, question, timer, chat, leaderboard, gifts. Chat và leaderboard được điền ở 07.04, effect ở 07.05.
- Theme token trong `src/styles/theme.css` (màu, bo góc, thời lượng animation). Component không hard-code màu. Có `prefers-reduced-motion`.
- Font stack Segoe UI → Noto Sans → Helvetica Neue → Arial, đều có đủ glyph tiếng Việt.
- Truncate/wrap xác định:
    - Prompt tối đa 4 dòng (line clamp), `overflow-wrap: anywhere`.
    - Tên game pack, tên người thắng, nhãn lựa chọn: một dòng, có ellipsis.
    - Ô chữ gợi ý tách theo grapheme, nên chữ có dấu tổ hợp vẫn là một ô.
- **Còn cần kiểm tra trực quan** trong OBS với UI TikTok LIVE thật để chốt số px của preset `tiktok`. Máy hiện chưa có trình duyệt để chụp màn hình tự động; việc này gộp vào soak test 4 giờ của module.

## Tài liệu liên quan

- [Overlay plan](../PLAN.md)
- [TypeScript standards](../../../docs/standards/TYPESCRIPT.md)
- [Question và timer](./03-question-timer.md)
