# 08.02d — Kích hoạt thiết bị trong Studio

- [x] Hiển thị form mã kích hoạt trong cửa sổ Studio và trạng thái sau khi mở lại.
- [x] Lưu thông tin thiết bị trong Windows Credential Manager bằng credential local cho mỗi Cloud origin.
- [x] Kiểm thử kho Windows thật, quyền IPC của cửa sổ và hành vi khi chưa cấu hình Cloud.

Kiểm trên Windows 10 với Rust 1.100 MSVC: `device_vault` ghi bộ token 4 KiB + 4 KiB vào Credential Manager thật, đọc lại sau khi mở store mới và từ chối kích hoạt lần hai. Test `onboarding` kiểm mã lỗi khi thiếu, sai hoặc không phải HTTPS origin. Cửa sổ Studio thật, đọc qua WebView2 DevTools: thiếu `LIVE_QUIZ_CLOUD_ORIGIN` hiện "Studio chưa được cấu hình địa chỉ Cloud." và ẩn form; có origin HTTPS hiện form; lệnh ngoài capability `device-activation` bị Tauri từ chối.

Host lấy `LIVE_QUIZ_CLOUD_ORIGIN` từ môi trường tiến trình khi khởi động, nếu không có thì dùng địa chỉ đóng sẵn lúc build ([ADR 0059](../../../docs/decisions/0059-studio-built-in-local-cloud.md)). Origin phải là HTTPS và không có path, query hoặc fragment. Người dùng lấy mã trên trang web quản lý tài khoản rồi nhập mã một lần và tên thiết bị trong Studio. WebView nhận trạng thái hoặc mã lỗi đã giới hạn qua IPC. Host gọi Cloud và lưu token bằng Rust.

Studio gửi phiên bản build trong request. Host hiện ở `0.1.0`. Cloud Core mặc định yêu cầu `1.0.0`, nên Cloud local đặt `CORE_MINIMUM_STUDIO_VERSION` và `CORE_PACKAGE_MINIMUM_STUDIO_VERSION` là `0.1.0` trong `infrastructure/local/compose.yaml`; test `local_cloud` khai đúng version của app để phát hiện khi hai bên lệch nhau. Chính sách phiên bản của Cloud quyết định kết quả khi kích hoạt thật.

Kho chia bản ghi thành các phần phù hợp giới hạn mỗi credential Windows. Marker được ghi sau khi các phần đều lưu thành công. Phần token chỉ có hiệu lực trong Studio khi marker tồn tại và toàn bộ dữ liệu đọc lại hợp lệ. Một activation đã lưu ngăn yêu cầu kích hoạt mới cho cùng origin. Quản lý thiết bị đã thu hồi, logout, refresh và vault cho các loại secret khác có phạm vi riêng.

## Tài liệu liên quan

- [08.02 — Onboarding và preflight](./02-onboarding.md)
- [08.02c — Client kích hoạt thiết bị](./02c-device-activation-client.md)
- [08.04 — Settings và secrets](./04-settings-secrets.md)
