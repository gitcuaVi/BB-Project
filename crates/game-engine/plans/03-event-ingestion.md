# 03.03 — Event ingestion

## Công việc

- [ ] Validate PlatformEvent.
- [ ] Route comment/gift/status theo handler.
- [ ] Bounded queue và backpressure.
- [ ] Ghi local receive time trước xử lý.
- [ ] Metrics accepted/rejected/dropped.

## Nghiệm thu

- Burst không làm runtime hết bộ nhớ.
- Event lỗi bị quarantine và không crash session.

## Tài liệu liên quan

- [Game Engine plan](../PLAN.md)
- [Platform Event contract](../../../contracts/plans/01-platform-event.md)
- [Connector Core plan](../../connector-core/PLAN.md)
