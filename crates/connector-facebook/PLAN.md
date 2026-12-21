# Module plan: Facebook Connector

## Trạng thái

`BLOCKED-BY-PLATFORM-ACCESS` cho tới khi 17.01 xác nhận bằng văn bản cách đọc comment Facebook Live realtime hợp lệ cho sản phẩm thương mại.

## Mục tiêu

Nhận comment Facebook Live bằng API chính thức và chuyển thành `PlatformEvent`, qua cùng Connector Core như YouTube.

## Work packages

### 17.01 — Feasibility và compliance

- [ ] Xác nhận API chính thức đọc comment realtime của live video (Graph API live comments/streaming) và điều kiện áp dụng: Page hay Profile, loại tài khoản.
- [ ] Xác nhận permissions, App Review, Business Verification và rate limit.
- [ ] Xác nhận cách nhận ID người bình luận ổn định (app-scoped hay page-scoped) và dữ liệu nào bị ẩn với app. Quyết định `platform_user_id`.
- [ ] Review cách lưu token (Page access token dài hạn) và dữ liệu người xem.
- [ ] Ghi kết quả vào một ADR mới (số kế tiếp còn trống) trước khi code. Nếu không có API hợp lệ, giữ module ở trạng thái blocked.

### 17.02 — Contract và adapter

- [ ] Thêm `facebook` vào `Platform`: schema, fixture, generated types, contract tests, Rust enum, `platform_name` và migration SQLite mới trong cùng commit. Kiểm Overlay preset an toàn.
- [ ] Implement `PlatformConnector` theo capability thực tế (comment trước; gift/follow chỉ khi API cho phép).
- [ ] Mapping, cursor, dedup, reconnect bằng fixture; chạy conformance suite.

### 17.03 — OAuth và discovery

- [ ] OAuth cho Studio, lưu token trong credential vault ([ADR 0053](../../docs/decisions/0053-studio-write-only-secrets.md)).
- [ ] Chọn live video đang phát; validate đang live.
- [ ] Health và quota fields cho Studio.

### 17.04 — Certification

- [ ] Conformance tests.
- [ ] Terms/privacy review và App Review.
- [ ] Feature flag và remote kill switch.

## Nghiệm thu

- Disconnect ngắn không chấm trùng comment.
- `platform_user_id` là ID người bình luận ổn định, không phải tên hiển thị.
- Không có event đặc thù Facebook lọt vào Game Engine.

## Không được làm

- Không lấy cookie phiên, không scraping, không dùng connector không chính thức trong bản production mặc định.
- Không log token hoặc nội dung comment thô ngoài debug opt-in.

## Phụ thuộc

Connector Core, [ADR 0055](../../docs/decisions/0055-multi-platform-sessions.md). Chạy cùng YouTube trong một phiên cần [03.08](../game-engine/plans/08-multi-source-ingress.md).

## Tài liệu liên quan

- [Connector Core](../connector-core/PLAN.md)
- [Platform Event contract](../../contracts/plans/01-platform-event.md)
- [TikTok Connector](../connector-tiktok/PLAN.md)
- [Module dependencies](../../docs/architecture/MODULE_DEPENDENCIES.md)
- [Kế hoạch kiến trúc tổng](../../LIVE_QUIZ_STUDIO_IMPLEMENTATION_PLAN.md)
