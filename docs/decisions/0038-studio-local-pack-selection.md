# 0038 — Studio lưu lựa chọn theo package ID

## Bối cảnh

Một bộ câu hỏi có thể có nhiều version cục bộ. Studio cần kiểm lại đúng version khi người dùng chọn hoặc khi mở app sau khi catalog thay đổi.

## Quyết định

Migration 9 lưu package ID đã chọn trong `app_settings`. Adapter SQLite liệt kê các version đã cài có câu hỏi bật và xác minh lại version bằng cùng repository Engine trước khi lưu. Mỗi trang có tối đa 25 mục. IPC cửa sổ chính chỉ trả title, version, package ID và trạng thái ngừng đề xuất. Khi catalog thu hồi, cùng transaction chặn package cho phiên mới và xóa lựa chọn nếu bị ảnh hưởng.

## Hệ quả

Studio dùng lựa chọn lưu bền cho mục bộ câu hỏi của preflight. Host kiểm lại khi mở bộ chọn hoặc hộp thoại preflight. Version ngừng đề xuất vẫn có thể chọn rõ ràng. Engine tiếp tục kiểm tính sẵn sàng khi bắt đầu phiên và giữ nguyên package đã pin cho phiên đang chạy.

## Tài liệu liên quan

- [08.02j — Chọn bộ câu hỏi đã tải](../../apps/studio/plans/02j-local-pack-picker.md)
- [ADR 0037 — Catalog và cursor](./0037-durable-catalog-checkpoint.md)
