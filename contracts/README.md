# Contracts

Nguồn thật cho dữ liệu trao đổi giữa Rust, TypeScript và PHP. Schema là nguồn thật; generated types không sửa tay.

## Cấu trúc

```text
contracts/
├── json-schema/<name>.v<major>.schema.json   # JSON Schema draft 2020-12
├── fixtures/<name>/valid/*.json              # message phải được chấp nhận
├── fixtures/<name>/invalid/*.json            # message phải bị từ chối
└── tests/                                    # contract tests (Node, TypeScript)
```

Mỗi fixture có wrapper dùng chung cho mọi ngôn ngữ:

```json
{
  "fixture_version": 1,
  "description": "Ý nghĩa của fixture",
  "expected_valid": true,
  "message": { "schema_version": 1, "...": "..." }
}
```

Fixture `invalid` chỉ nên sai đúng một điểm so với một message hợp lệ để lỗi bị cô lập.

## Chạy kiểm thử

```powershell
cd contracts
npm ci
npm run check   # tsc --noEmit + node --test
```

Test tự phát hiện mọi schema trong `json-schema/` và chạy toàn bộ fixture tương ứng, nên thêm schema mới chỉ cần thêm schema + fixture.

## PlatformEvent v1

Schema: [platform-event.v1.schema.json](./json-schema/platform-event.v1.schema.json).

| Field | Bắt buộc | Ghi chú |
|---|---|---|
| `schema_version` | Có | Luôn là `1` |
| `event_id` | Có | Opaque, 1–256 ký tự; `(platform, event_id)` là khóa dedup |
| `platform` | Có | `youtube`, `tiktok`, `simulator` |
| `room_id` | Có | Opaque, 1–256 ký tự |
| `event_type` | Có | `comment`, `gift`, `like_batch`, `follow`, `share`, `join`, `subscription`, `connector_status` |
| `user` | Trừ `connector_status` | `platform_user_id` là định danh; `display_name` (≤128) chỉ để hiển thị |
| `content` | Có | Payload theo `event_type` |
| `occurred_at` | Có | UTC (`Z`) lúc connector nhận; chỉ audit |
| `platform_created_at` | Không | UTC do nền tảng cấp; chỉ audit |
| `local_received_at_monotonic_ms` | Có | Monotonic ms; nguồn duy nhất cho cửa sổ đáp án và người nhanh nhất |
| `extensions` | Không | Field riêng connector (≤32 key); Game Engine không dùng để chấm |

Giới hạn: comment text 1–500 ký tự (đếm theo code point), URL avatar chỉ `https://` và ≤2048 ký tự, `error_code` dạng `snake_case`.

Quyết định thiết kế:

- Top-level `additionalProperties: false`. Field mới của connector đi vào `extensions`; field mới của contract đi qua thay đổi schema có review.
- Connector **không** trim/chuẩn hóa comment text; chuẩn hóa đáp án thuộc `crates/domain`.
- Event type lạ bị từ chối tại boundary thay vì đi vào Game Engine.

## Trạng thái validator đa ngôn ngữ

- TypeScript (Ajv strict): có.
- Rust, PHP: chưa có; sẽ dùng chung `fixtures/` khi các module tương ứng được dựng.

## Tài liệu liên quan

- [Contracts plan](./PLAN.md)
- [Contract rules](../docs/architecture/CONTRACT_RULES.md)
- [Testing standards](../docs/standards/TESTING.md)
- [Chỉ mục triển khai](../IMPLEMENTATION_INDEX.md)
