# 00.01 — Platform Event

## Phạm vi

Định nghĩa event chung cho comment, gift, follow, share, join và connector status.

## Công việc

- [x] Chốt enum `platform` và `event_type`.
- [x] Chốt `event_id`, `room_id`, user identity và content payload.
- [x] Phân biệt `platform_created_at` với `local_received_at_monotonic_ms`.
- [x] Đặt giới hạn độ dài text, display name và URL.
- [x] Tạo fixture comment/gift/status.
- [x] Tạo fixture lỗi thiếu ID, text quá dài và event type lạ.

## Kết quả

- Schema: [platform-event.v1.schema.json](../json-schema/platform-event.v1.schema.json); mô tả field tại [contracts README](../README.md#platformevent-v1).
- Fixtures: `fixtures/platform-event/valid` (12) và `fixtures/platform-event/invalid` (19).
- `occurred_at` (UTC lúc connector nhận, bắt buộc theo Contract rules) tách khỏi `platform_created_at` (optional) và `local_received_at_monotonic_ms` (dùng xếp hạng).
- Validator Rust/TypeScript/PHP đều dùng cùng schema/fixture và khớp `expected_valid` (nghiệm thu cấp module tại [Contracts plan](../PLAN.md)).

## Nghiệm thu

- Schema từ chối event thiếu định danh.
- Connector có thể giữ field riêng trong `extensions` mà không phá consumer.
- Không dùng display name làm user ID.

## Tài liệu liên quan

- [Contracts plan](../PLAN.md)
- [Contract rules](../../docs/architecture/CONTRACT_RULES.md)
- [Connector Core plan](../../crates/connector-core/PLAN.md)
