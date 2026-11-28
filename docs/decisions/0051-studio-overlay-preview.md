# 0051 — Credential chỉ đọc cho cửa sổ xem trước Overlay

## Bối cảnh

Streamer cần xem Overlay 9:16 từ Studio trong khi OBS vẫn phụ trách phát âm và xác nhận playback.

## Quyết định

Studio mở một WebView riêng hiển thị bundle Overlay từ đúng địa chỉ loopback của runtime. Cửa sổ dùng một credential ephemeral dành cho `/ws/overlay`. Native host truyền credential qua URL fragment và Overlay dùng credential trong handshake WebSocket. Luồng snapshot và delta giữ nguyên định dạng v1. Cửa sổ xem trước chạy im lặng, có giới hạn điều hướng và đóng độc lập với cửa sổ chính.

## Hệ quả

Local API nhận credential xem trước ở luồng state. Các đường voice và control áp dụng role riêng. Monitor Browser Source chỉ ghi nhận client OBS đã định danh. Credential xem trước dùng lại khi đóng mở trong cùng runtime và hết hiệu lực khi Studio thoát.

## Tài liệu liên quan

- [08.03a — Xem trước Overlay trong Studio](../../apps/studio/plans/03a-overlay-preview.md)
- [ADR 0022 — Xác thực phiên Local API](./0022-local-session-auth.md)
- [ADR 0045 — Trạng thái OBS Browser Source](./0045-studio-obs-browser-source-connection.md)
