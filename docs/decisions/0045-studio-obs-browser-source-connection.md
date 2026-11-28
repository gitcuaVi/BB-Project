# 0045 — Studio kiểm kết nối Browser Source qua state sync

## Bối cảnh

Sau khi dán URL vào OBS, người vận hành cần kiểm nguồn đã kết nối tới Local API và bắt đầu đồng bộ trạng thái.

## Quyết định

State Sync có một bộ theo dõi tùy chọn gắn với một overlay client ID. Studio cấu hình ID `obs-main`. Local API tăng bộ đếm khi socket đã xác thực, gửi `hello` hợp lệ và đã được gửi trạng thái ban đầu. Bộ đếm giảm khi socket đóng, timeout hoặc server dừng. Tauri cung cấp kết quả hiện tại qua IPC cho cửa sổ chính.

## Hệ quả

Kết nối của client khác không ảnh hưởng trạng thái Browser Source của Studio. Nguồn vẫn được báo kết nối nếu còn một socket đã bắt tay. Preflight audio giữ cảnh báo cho đến khi có kiểm playback riêng. Schema state sync và quyền của overlay giữ nguyên.

## Tài liệu liên quan

- [08.02r — Kiểm kết nối OBS Browser Source](../../apps/studio/plans/02r-obs-browser-source-connection.md)
- [05.04 — WebSocket state sync](../../crates/local-api/plans/04-websocket-sync.md)
- [ADR 0044 — URL OBS Browser Source theo lượt chạy](./0044-studio-obs-browser-source-url.md)
