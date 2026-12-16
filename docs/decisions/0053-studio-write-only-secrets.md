# 0053 — Secret chỉ ghi một chiều từ UI

## Bối cảnh

Streamer cần nhập khóa OpenAI và sau này là token nền tảng. WebView hiển thị nội dung từ shell của Studio, nên mọi giá trị trả về WebView có thể nằm trong DOM, bộ nhớ và công cụ chẩn đoán.

## Quyết định

UI gửi secret qua một IPC ghi (`save_secret`) tới host Rust; host kiểm định dạng, lưu vào Windows Credential Manager và chỉ trả về trạng thái "đã cấu hình" theo loại khóa. Không có lệnh đọc giá trị. Cập nhật là ghi đè, thu hồi là xóa mục. Loại khóa là tập đóng do runtime định nghĩa; mỗi loại có quy tắc kiểm định riêng và UI không tự đặt tên mục lưu trữ. Mục lưu trữ mang tên profile (live hoặc simulator) để hồ sơ thử không dùng hoặc xóa khóa thật. `SecretValue` không implement `Display`, `Serialize` và `Debug` che giá trị.

## Phương án đã cân nhắc

Cho UI đọc lại giá trị để hiển thị dạng che làm secret đi qua WebView. Lưu secret trong SQLite hoặc file settings trái quy tắc kiến trúc. Dùng biến môi trường không cho người dùng thêm hoặc thu hồi trong app.

## Hệ quả

Người dùng phải nhập lại khi muốn sửa một ký tự. Lỗi khi kho không khả dụng được báo bằng mã cố định, không kèm chi tiết từ hệ điều hành. Connector và Voice Runtime sẽ lấy secret qua trait kho phía native, không qua IPC.

## Trạng thái

Chấp nhận cho 08.04a.

## Tài liệu liên quan

- [08.04 — Settings và secrets](../../apps/studio/plans/04-settings-secrets.md)
- [ADR 0033 — Credential thiết bị](./0033-studio-device-credential-vault.md)
