# Module plan: YouTube Connector

## Mục tiêu

Nhận YouTube Live chat bằng API chính thức và chuyển thành PlatformEvent.

## Work packages

### 09.01 — OAuth và account

- [~] OAuth flow và token refresh. Giao thức xong ở [09.01a](./plans/01a-oauth-client.md); trình duyệt và loopback listener trong Studio thuộc 09.01b.
- [ ] Lưu token trong credential vault. 09.01b.
- [~] Revoke/disconnect. Gọi revoke endpoint xong ở [09.01a](./plans/01a-oauth-client.md); nút ngắt kết nối thuộc 09.01b.

### 09.02 — Live discovery

- [ ] Liệt kê/chọn broadcast phù hợp.
- [ ] Lấy liveChatId.
- [ ] Validate live chat active.

### 09.03 — Streaming chat

- [ ] Dùng `liveChatMessages.streamList`.
- [x] Parse text message và author details. Kiểm bằng fixture ở [09.04a](./plans/04a-fixture-conformance.md).
- [x] Resume bằng page token. Kiểm bằng fixture ở [09.04a](./plans/04a-fixture-conformance.md).
- [ ] Reconnect/backoff/quota handling.

### 09.04 — Tests và diagnostics

- [~] Recorded fixtures. Fixture theo tài liệu API đã có ([09.04a](./plans/04a-fixture-conformance.md)); bản ghi từ live thật chờ 09.01.
- [x] Duplicate/reorder/reconnect tests. [09.04a](./plans/04a-fixture-conformance.md)
- [ ] Health và quota UI fields.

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
