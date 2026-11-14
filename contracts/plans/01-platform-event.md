# 00.01 — Platform Event

## Phạm vi

Định nghĩa event chung cho comment, gift, follow, share, join và connector status.

## Công việc

- [ ] Chốt enum `platform` và `event_type`.
- [ ] Chốt `event_id`, `room_id`, user identity và content payload.
- [ ] Phân biệt `platform_created_at` với `local_received_at_monotonic_ms`.
- [ ] Đặt giới hạn độ dài text, display name và URL.
- [ ] Tạo fixture comment/gift/status.
- [ ] Tạo fixture lỗi thiếu ID, text quá dài và event type lạ.

## Nghiệm thu

- Schema từ chối event thiếu định danh.
- Connector có thể giữ field riêng trong `extensions` mà không phá consumer.
- Không dùng display name làm user ID.

## Tài liệu liên quan

- [Contracts plan](../PLAN.md)
- [Contract rules](../../docs/architecture/CONTRACT_RULES.md)
- [Connector Core plan](../../crates/connector-core/PLAN.md)
