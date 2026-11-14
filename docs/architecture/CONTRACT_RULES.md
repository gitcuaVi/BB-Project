# Quy tắc contract

## Phạm vi

Áp dụng cho JSON Schema, OpenAPI, WebSocket messages, platform events, cloud sync và generated types.

## Versioning

- Mọi top-level message có `schema_version`.
- Thêm optional field là compatible khi consumer bỏ qua được.
- Xóa/đổi nghĩa/đổi type field là breaking change.
- Breaking change yêu cầu major version mới và migration period.
- Enum consumer phải xử lý unknown value tại boundary.

## Field rules

- ID là opaque string; không suy luận cấu trúc.
- Timestamp trao đổi là UTC ISO-8601; deadline nội bộ dùng monotonic representation.
- Duration có hậu tố `_ms` hoặc đơn vị rõ.
- Count là integer không âm.
- User-generated string có max length trong schema và runtime.
- Optional khác nullable; không trộn hai ý nghĩa.

## Event rules

- Event có `event_id`, `event_type`, `occurred_at` và version.
- Event name dùng quá khứ.
- Event đã phát là immutable.
- Consumer phải idempotent.
- Không đưa secret vào event.

## Command rules

- Command có `command_id`, actor/context và expected state khi cần.
- Command name dùng động từ.
- Result phân biệt accepted/rejected/duplicate.
- Retry cùng ID trả lại kết quả tương đương.

## Generated code

- Schema là nguồn thật.
- Generated types không sửa tay.
- CI kiểm tra generated-code drift.
- Rust/TS/PHP dùng cùng fixture contract.

## Phát hành

- Schema có trong `contracts/compat/released-schemas.json` là đã phát hành; CI (`npm run check:compat`) chặn mọi thay đổi breaking so với base.
- Không xóa mục khỏi danh sách phát hành. Breaking change phải đi qua file major version mới.

## Checklist thay đổi contract

- [ ] Cập nhật schema/OpenAPI.
- [ ] Cập nhật valid/invalid fixtures.
- [ ] Regenerate types.
- [ ] Chạy contract tests ba ngôn ngữ.
- [ ] Kiểm tra backward compatibility.
- [ ] Cập nhật module plan và functional flow nếu behavior đổi.

## Tài liệu liên quan

- [Contracts plan](../../contracts/PLAN.md)
- [Testing standards](../standards/TESTING.md)
- [Module dependencies](./MODULE_DEPENDENCIES.md)
- [Documentation standards](../standards/DOCUMENTATION.md)

