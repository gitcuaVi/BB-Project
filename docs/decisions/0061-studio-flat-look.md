# 0061 — Studio dùng font Windows và hộp xác nhận trong trang

## Bối cảnh

Studio là công cụ nhìn lâu và bấm nhanh giữa buổi live, còn Overlay là hình cho người xem. Hai bên dùng chung font Baloo 2 và khối nổi khiến thanh điều hướng, phím và bảng của Studio nặng và khó quét bằng mắt. Các câu hỏi xác nhận hiện bằng hộp thoại nền sáng của Windows, lệch với cửa sổ tối.

## Quyết định

1. **Studio chỉ dùng Segoe UI.** Bỏ tệp font trong `apps/studio/shell/fonts` và bỏ `font-src` khỏi CSP. Quyết định này thay phần nói về Studio trong [ADR 0060](./0060-bundled-font.md); Overlay vẫn mang theo Baloo 2.
2. **Cả hai giao diện dùng thẻ phẳng, viền mảnh.** Màu có nghĩa (mint, vàng, san hô) giữ nguyên và vẫn trùng giữa hai bên.
3. **Xác nhận bằng phần tử `<dialog>` trong trang** (`shell/confirmation.js`), thay cho `window.confirm`. Cửa sổ chính không còn quyền `dialog:allow-message`.

## Phương án đã cân nhắc

- **Giữ Baloo 2 cho tên ứng dụng và tiêu đề:** thêm một font thứ hai và 42 KB chỉ cho vài dòng chữ.
- **Giữ hộp thoại của Windows:** không đổi được màu, và cần cấp quyền cho trang.

## Hệ quả

- `tauri-plugin-dialog` vẫn được dùng từ Rust cho hộp lưu tệp và preflight. Plugin này vẫn thay `window.confirm`, mà trang không còn quyền gọi, nên script không được dùng `confirm`, `alert` hay `prompt`. Test giữ điều kiện này.
- Trong lúc câu hỏi đang mở, phần còn lại của trang và phím tắt không nhận thao tác, giống hộp thoại trước đây. Focus nằm ở nút **Quay lại**.

## Trạng thái

Chấp nhận (2026-12-28).

## Tài liệu liên quan

- [0060 — Overlay mang theo font Baloo 2](./0060-bundled-font.md)
- [08.07 — Giao diện Studio](../../apps/studio/plans/06-control-room.md)
- [08.03e — Xác nhận hành động phá hủy](../../apps/studio/plans/03e-destructive-confirmation.md)
- [07.06 — Giao diện Overlay](../../apps/overlay/plans/06-visual-design.md)
