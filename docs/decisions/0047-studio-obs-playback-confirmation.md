# 0047 — Studio gắn xác nhận playback với đợt kết nối OBS

## Bối cảnh

Kết nối WebSocket xác nhận Browser Source đã bắt đầu nhận trạng thái. Để xác nhận đường âm qua mixer, người vận hành kiểm hình và âm trong OBS rồi ghi kết quả trong Studio.

## Quyết định

Local API cấp số thế hệ khi socket đầu tiên của Browser Source hoàn thành bắt tay. Thế hệ có hiệu lực trong thời gian còn ít nhất một socket. Host lưu xác nhận của người vận hành trong bộ nhớ và gắn với thế hệ hiện tại. Hộp thoại preflight đọc lại trạng thái khi mở. Nút xác nhận và bỏ xác nhận gửi giá trị đặt rõ ràng qua IPC.

## Hệ quả

Preflight báo đạt cho playback khi xác nhận khớp đợt kết nối hiện tại. Ngắt toàn bộ socket, khởi động lại Studio hoặc bỏ xác nhận đưa playback về cảnh báo. Phần đo tự động qua mixer thuộc tích hợp OBS WebSocket.

## Tài liệu liên quan

- [08.02t — Xác nhận hình và âm OBS trong preflight](../../apps/studio/plans/02t-obs-playback-preflight.md)
- [ADR 0045 — Studio kiểm kết nối Browser Source](./0045-studio-obs-browser-source-connection.md)
- [ADR 0046 — Trang thử hình và âm trong OBS](./0046-studio-obs-diagnostics-page.md)
