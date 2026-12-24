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
    - **Nhiều nền tảng cùng lúc** (2026-12-22, [ADR 0055](../../../docs/decisions/0055-multi-platform-sessions.md)): liệt kê cách nhau bởi dấu phẩy, ví dụ `?safe_area=youtube,tiktok`. Mỗi cạnh lấy giá trị lớn nhất của các nền tảng đã liệt kê (`youtube,tiktok` → 240 / 420 / 48 px). Một tên sai làm cả giá trị rơi về `tiktok`, để lỗi gõ không lặng lẽ thu nhỏ vùng an toàn. Hàm `resolveSafeArea` trong `src/layout/stage.ts`.
- **Chiều cao theo nội dung** (2026-12-22): trước đó các vùng có chiều cao cố định nên thẻ kết quả, câu có ảnh và câu trắc nghiệm bị cắt trên preset `tiktok`. Giờ câu hỏi, timer và kết quả lấy đủ chỗ. Khi chật, chat co trước, rồi tới các hạng dưới của bảng xếp hạng (ẩn trọn hàng, luôn giữ hạng đầu), cuối cùng là ảnh câu hỏi. Khi đã có kết quả, câu hỏi thu gọn: ẩn chủ đề, prompt còn tối đa 2 dòng, lựa chọn xếp hai cột và mỗi nhãn một dòng; thẻ kết quả ghi đủ đáp án và giải thích.
- [layout.browser.test.tsx](../tests/layout.browser.test.tsx) đo bố cục trong Chromium headless vì jsdom không tính layout. Test tự tìm Edge hoặc Chrome, hoặc dùng `LQS_TEST_CHROMIUM`; máy không có trình duyệt thì bỏ qua, CI thì báo lỗi.
- 6 vùng theo kế hoạch tổng mục 6.5: header, question, timer, chat, leaderboard, gifts. Chat và leaderboard được điền ở 07.04, effect ở 07.05.
- Theme token trong `src/styles/theme.css` (màu, bo góc, thời lượng animation). Component không hard-code màu. Có `prefers-reduced-motion`.
- Font Baloo 2 đóng gói cùng bundle ([ADR 0060](../../../docs/decisions/0060-bundled-font.md)); Segoe UI, Noto Sans, Helvetica Neue và Arial dự phòng cho chữ ngoài bảng Latin.
- Truncate/wrap xác định:
    - Prompt và nhãn lựa chọn hiện đủ khi đang nhận đáp án; cỡ chữ theo độ dài ([07.06](./06-visual-design.md)).
    - Tên game pack và tên người chơi: một dòng, có ellipsis.
    - Ô chữ gợi ý tách theo grapheme, nên chữ có dấu tổ hợp vẫn là một ô.
- OBS Browser Source đã render ở 1080×1920 và 720×1280 qua [15.02b](../../../tests/plans/03-obs-browser-source.md). Còn đối chiếu vùng an toàn của preset `tiktok` với giao diện TikTok LIVE thật.

## Tài liệu liên quan

- [Overlay plan](../PLAN.md)
- [TypeScript standards](../../../docs/standards/TYPESCRIPT.md)
- [Question và timer](./03-question-timer.md)
- [07.06 — Giao diện Overlay](./06-visual-design.md)
