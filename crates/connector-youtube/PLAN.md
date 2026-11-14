# Module plan: YouTube Connector

## Mục tiêu

Nhận YouTube Live chat bằng API chính thức và chuyển thành PlatformEvent.

## Work packages

### 09.01 — OAuth và account

- [ ] OAuth flow và token refresh.
- [ ] Lưu token trong credential vault.
- [ ] Revoke/disconnect.

### 09.02 — Live discovery

- [ ] Liệt kê/chọn broadcast phù hợp.
- [ ] Lấy liveChatId.
- [ ] Validate live chat active.

### 09.03 — Streaming chat

- [ ] Dùng `liveChatMessages.streamList`.
- [ ] Parse text message và author details.
- [ ] Resume bằng page token.
- [ ] Reconnect/backoff/quota handling.

### 09.04 — Tests và diagnostics

- [ ] Recorded fixtures.
- [ ] Duplicate/reorder/reconnect tests.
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
