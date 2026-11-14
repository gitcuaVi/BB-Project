# Module plan: TikTok Connector

## Trạng thái

`BLOCKED-BY-PLATFORM-ACCESS` cho tới khi có phương thức truy cập LIVE realtime hợp lệ cho sản phẩm thương mại.

## Work packages

### 14.01 — Feasibility và compliance

- [ ] Xác nhận API/SDK/partner program bằng văn bản.
- [ ] Xác nhận scopes, rate limits và app review.
- [ ] Review cách lưu token và dữ liệu người xem.

### 14.02 — Adapter

- [ ] Implement Connector Core trait.
- [ ] Mapping comment/gift/follow theo capability thực tế.
- [ ] Reconnect, cursor và dedup fixtures.

### 14.03 — Certification

- [ ] Conformance tests.
- [ ] Terms/privacy review.
- [ ] Feature flag và remote kill switch.

## Không được làm

- Không lấy cookie phiên theo cách không an toàn.
- Không đưa scraping/unofficial connector vào bản production mặc định.
- Không để TikTok-specific event lọt vào Game Engine.

## Tài liệu liên quan

- [Connector Core](../connector-core/PLAN.md)
- [Platform Event contract](../../contracts/plans/01-platform-event.md)
- [Module dependencies](../../docs/architecture/MODULE_DEPENDENCIES.md)
- [Kế hoạch kiến trúc tổng](../../LIVE_QUIZ_STUDIO_IMPLEMENTATION_PLAN.md)
