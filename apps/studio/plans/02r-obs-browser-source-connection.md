# 08.02r — Kiểm kết nối OBS Browser Source

- [x] Theo dõi Browser Source của Studio sau khi xác thực, nhận `hello` và gửi xong trạng thái ban đầu.
- [x] Hiển thị kết quả kiểm tra kết nối trong cửa sổ Studio.
- [x] Kiểm mở socket, bắt tay, nhiều kết nối, ngắt kết nối và nguồn overlay khác.

Trạng thái này phản ánh kết nối overlay qua Local API. Nghiệm thu audio trên mixer OBS thuộc phần kiểm audio.

Sau khi lưu URL trong OBS, bấm **Kiểm tra kết nối** trong Studio. Kết quả tại thời điểm bấm phân biệt chưa cấp URL, đang chờ Browser Source hoặc đã kết nối. Studio giữ cảnh báo playback trong preflight cho tới khi có kiểm audio.

Rust CI chạy test Local API loopback để đối chiếu vòng đời kết nối. Studio CI chạy test giao diện với IPC mô phỏng.

## Tài liệu liên quan

- [08.02 — Onboarding và preflight](./02-onboarding.md)
- [08.02q — Thiết lập OBS Browser Source](./02q-obs-browser-source-setup.md)
- [05.04 — WebSocket state sync](../../../crates/local-api/plans/04-websocket-sync.md)
- [ADR 0045 — Theo dõi kết nối Browser Source](../../../docs/decisions/0045-studio-obs-browser-source-connection.md)
