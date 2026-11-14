# Module plan: Connector Core

## Mục tiêu

Interface chung để Game Engine không phụ thuộc API của nền tảng cụ thể.

## Work packages

### 04.01 — Connector trait

- [ ] connect/disconnect/health/subscribe/resume.
- [ ] Capability flags comment/gift/follow/share.
- [ ] Stable connector error codes.

### 04.02 — Normalization pipeline

- [ ] Raw event → PlatformEvent.
- [ ] Identity mapping.
- [ ] Timestamp mapping.
- [ ] Payload size limits.

### 04.03 — Reliability

- [ ] Backoff/reconnect contract.
- [ ] Cursor/checkpoint.
- [ ] Dedup responsibility boundary.
- [ ] Fixture conformance suite.

## Nghiệm thu

- Mock connector thay thế được connector thật mà Engine không đổi code.
- Mọi connector chạy cùng conformance tests.

## Tài liệu liên quan

- [YouTube Connector](../connector-youtube/PLAN.md)
- [TikTok Connector](../connector-tiktok/PLAN.md)
- [Platform Event contract](../../contracts/plans/01-platform-event.md)
- [Module dependencies](../../docs/architecture/MODULE_DEPENDENCIES.md)
