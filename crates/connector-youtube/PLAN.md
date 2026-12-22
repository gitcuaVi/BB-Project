# Module plan: YouTube Connector

## Mục tiêu

Nhận YouTube Live chat bằng API chính thức và chuyển thành PlatformEvent.

## Work packages

### 09.01 — OAuth và account

- [x] OAuth flow trong Studio: giao thức ở [09.01a](./plans/01a-oauth-client.md), trình duyệt và loopback listener ở [09.01b](./plans/01b-studio-oauth-flow.md). Dùng refresh token để lấy access token thuộc 09.02.
- [x] Lưu token trong credential vault. [09.01b](./plans/01b-studio-oauth-flow.md)
- [x] Revoke/disconnect, gồm nút Ngắt kết nối và thu hồi ở Google. [09.01b](./plans/01b-studio-oauth-flow.md)
- [ ] Thử với Google thật bằng OAuth client Desktop app và tài khoản test.

### 09.02 — Live discovery

- [x] Liệt kê/chọn broadcast phù hợp. [09.02](./plans/02-live-discovery.md)
- [x] Lấy liveChatId. [09.02](./plans/02-live-discovery.md)
- [x] Validate live chat active: buổi đang `live` và có `liveChatId`. Chưa đọc thử tin nhắn; lỗi `liveChatEnded` hiện ở 09.03.

### 09.03 — Streaming chat

- [~] Dùng `liveChatMessages.streamList`. Hiện dùng polling `liveChatMessages.list` ([ADR 0056](../../docs/decisions/0056-youtube-chat-polling-transport.md)); `streamList` chờ gọi thử với kênh thật.
- [x] Parse text message và author details. Kiểm bằng fixture ở [09.04a](./plans/04a-fixture-conformance.md).
- [x] Resume bằng page token. Kiểm bằng fixture ở [09.04a](./plans/04a-fixture-conformance.md).
- [x] Reconnect/backoff/quota handling. [09.03](./plans/03-chat-transport.md)
- [x] Nối vào Studio: token source, đưa event vào Engine, phiên Live, nút Bắt đầu và Dừng. [09.05](./plans/05-studio-live-chat.md)
- [ ] Lưu cursor để resume sau khi khởi động lại (hoãn: dedup bền của Engine đủ đảm bảo tính đúng).

### 09.04 — Tests và diagnostics

- [~] Recorded fixtures. Fixture theo tài liệu API đã có ([09.04a](./plans/04a-fixture-conformance.md)); bản ghi từ live thật chờ 09.01.
- [x] Duplicate/reorder/reconnect tests. [09.04a](./plans/04a-fixture-conformance.md)
- [x] Health và quota UI fields (2026-12-22). Panel "Đọc chat YouTube" ghi tình trạng kết nối khi đang đọc (kết nối tốt, chập chờn, đang nối lại) và quota ước tính của lượt đọc (`pages_read × 5` trên hạn mức mặc định 10.000/ngày), cảnh báo khi vượt 80%. Đây là cận dưới: lần gọi lỗi cũng tốn quota, và app khác dùng chung dự án Google Cloud không được tính. Health theo nguồn cũng có trên state stream và panel "Nguồn live" (08.05).

## Nghiệm thu

- Disconnect ngắn không chấm trùng message.
- Author channel ID là user identity, không phải display name.

## Tham khảo

<https://developers.google.com/youtube/data/live/reference/rest/v3/liveChatMessages/streamList>

## Tài liệu liên quan

- [Connector Core](../connector-core/PLAN.md)
- [Platform Event contract](../../contracts/plans/01-platform-event.md)
- [Functional flows](../../docs/architecture/FUNCTIONAL_FLOWS.md)
- [Troubleshooting map](../../docs/operations/TROUBLESHOOTING_MAP.md)
