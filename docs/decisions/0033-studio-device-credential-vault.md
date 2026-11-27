# 0033 — Credential thiết bị do Studio native sở hữu

## Bối cảnh

Cloud cấp cặp token khi streamer nhập mã kích hoạt một lần trong Studio. Token cần dùng lại sau khi mở app và có thể dài hơn giới hạn của một mục trong Windows Credential Manager.

## Quyết định

Host lấy một HTTPS origin từ cấu hình tiến trình. WebView chính gửi mã và tên thiết bị qua hai quyền IPC giới hạn cho onboarding. Rust kiểm request, gọi Cloud trực tiếp, kiểm token response và chỉ trả trạng thái hoặc mã lỗi an toàn về UI. Credential Manager lưu cặp token theo origin với phạm vi máy cục bộ. Rust ghi các phần credential rồi công bố marker cuối cùng. Phần lẻ chưa hoàn tất không được đọc như một activation đã lưu.

## Phương án đã cân nhắc

Lưu JSON token vào SQLite hoặc WebView làm tăng phạm vi truy cập secret. Lưu một blob duy nhất trong Credential Manager không chứa được cặp token ở kích thước tối đa của hợp đồng. Ghi hai token riêng không có marker làm thiếu thông tin phân biệt bản ghi hoàn tất sau lỗi giữa các lần ghi.

## Hệ quả

Host dùng `keyring-core` và `windows-native-keyring-store` để gọi Windows Credential Manager qua Rust an toàn. App chỉ chạy một activation mỗi lần và giữ credential đã lưu cho origin. Rotation và xóa credential thuộc các phần quản lý thiết bị sau. Khi Cloud đã cấp token mà kho không lưu được, Studio thử lại một lần rồi báo `activation_not_saved`: mã đã bị dùng, người dùng xóa thiết bị trên trang quản lý tài khoản trước khi dùng mã mới. Bản ghi hỏng (`vault_failed`) và bản ghi của origin cũ chưa có đường reset trong app; phần quản lý thiết bị sẽ thêm lệnh xóa. Runtime và Engine vẫn có thể khởi động khi Cloud chưa được cấu hình.

## Trạng thái

Chấp nhận cho 08.02d.

## Tài liệu liên quan

- [08.02d — Kích hoạt thiết bị trong Studio](../../apps/studio/plans/02d-device-activation-desktop.md)
- [Device token response v1](../../contracts/json-schema/device-token-response.v1.schema.json)
- [Windows native keyring store](https://docs.rs/windows-native-keyring-store/1.1.0/windows_native_keyring_store/)
