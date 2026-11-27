# 08.02a — Checklist trước buổi live

- [x] Xác định blocker khi thiếu connector, game pack hoặc toàn bộ đường phát voice.
- [x] Hiển thị cảnh báo khi chỉ có voice fallback hoặc chưa kiểm tra OBS và audio.
- [x] Cho phép xem checklist từ tray Studio và kiểm tra phân loại bằng unit test.

`apps/studio/runtime` sở hữu quy tắc phân loại. Host chuyển kết quả thành nội dung dialog. Bản đầu chỉ dùng trạng thái đã biết khi runtime khởi động. Connector, game pack, OBS và Browser Source chưa được kết nối từ Studio. Clip fallback đã được gắn vào Voice Runtime, còn việc nghe được audio trong OBS cần kiểm riêng.

Bản desktop Windows GNU build và chạy thử đạt. Đã kiểm hộp thoại từ tray qua Windows UI Automation, ba unit test phân loại và bốn bài kiểm lifecycle. Runtime lúc khởi động trả `/ready` HTTP 503 khi checklist còn blocker.

Mục tiếp theo của 08.02 dùng kết quả để bảo vệ lệnh StartSession và cập nhật `/ready`. Simulator giữ chế độ kiểm thử riêng.

## Tài liệu liên quan

- [08.02 — Onboarding và preflight](./02-onboarding.md)
- [Luồng bắt đầu phiên live](../../../docs/architecture/FUNCTIONAL_FLOWS.md)
- [Voice fallback](../../../crates/voice-runtime/plans/05-fallback.md)
