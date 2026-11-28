# 0049 — Studio điều khiển phiên Simulator qua Engine worker

## Bối cảnh

Cửa sổ Studio cần mở phiên thử với gói đã chọn và nhận biết phiên đang mở sau khi khởi động lại ứng dụng.

## Quyết định

Runtime chế độ thử cấp một handle native cho `start_session` và `abort_session`. Handle dùng cùng queue của Engine worker, preflight và command receipt với Local API. Native host đọc gói đã chọn và phiên đang mở từ SQLite của hồ sơ thử. IPC cửa sổ chính trả trạng thái và định danh phiên. Nút kết thúc xác nhận với người vận hành, sau đó gửi ID của phiên đang hiển thị.

## Hệ quả

Lặp yêu cầu bắt đầu trả phiên đang mở. Yêu cầu kết thúc lặp lại sau khi phiên đóng trả trạng thái rỗng. ID cũ bị từ chối khi có phiên khác. Panel nằm trong chế độ Simulator và trạng thái phiên tiếp tục theo vòng đời SQLite của hồ sơ thử.

## Tài liệu liên quan

- [08.02w — Điều khiển phiên Simulator](../../apps/studio/plans/02w-simulator-session-controls.md)
- [ADR 0048 — Hồ sơ dữ liệu Simulator](./0048-studio-simulator-profile.md)
- [05.03 — Command API](../../crates/local-api/plans/03-command-api.md)
