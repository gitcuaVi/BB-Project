# Module plan: Contracts

## Mục tiêu

Định nghĩa hợp đồng dữ liệu có version để Rust, TypeScript và PHP giao tiếp mà không tự diễn giải khác nhau.

## Work packages

1. [Platform Event](./plans/01-platform-event.md)
2. [Game Command](./plans/02-game-command.md)
3. [Game Snapshot và Overlay Delta](./plans/03-game-state.md)
4. [Cloud Sync](./plans/04-cloud-sync.md)

## Cấu trúc code dự kiến

```text
contracts/
├── json-schema/
├── openapi/
├── events/
├── fixtures/
└── generated/
```

## Tiêu chí hoàn thành module

- Tất cả schema có `schema_version`.
- Có fixture hợp lệ và không hợp lệ.
- Rust/TypeScript/PHP validate cùng kết quả.
- CI phát hiện breaking change không tăng major version.

## Tài liệu liên quan

- [Chỉ mục triển khai](../IMPLEMENTATION_INDEX.md)
- [Contract rules](../docs/architecture/CONTRACT_RULES.md)
- [Testing standards](../docs/standards/TESTING.md)
- [Chỉ mục tài liệu](../docs/README.md)
