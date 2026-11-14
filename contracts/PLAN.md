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

- [x] Tất cả schema có `schema_version`.
- [x] Có fixture hợp lệ và không hợp lệ.
- [ ] Rust/TypeScript/PHP validate cùng kết quả. TypeScript và PHP đã có, 213/213 fixture khớp. **Bị chặn:** validator Rust cần MinGW binutils hoặc MSVC Build Tools, vì crate `jsonschema` kéo theo `getrandom`.
- [x] CI phát hiện breaking change không tăng major version: `npm run check:compat` + [compat/released-schemas.json](./compat/released-schemas.json).

Generated types thuộc work package [13.01 contracts-ts](../packages/PLAN.md), không thuộc điều kiện đóng module này.

## Tài liệu liên quan

- [Chỉ mục triển khai](../IMPLEMENTATION_INDEX.md)
- [Contract rules](../docs/architecture/CONTRACT_RULES.md)
- [Testing standards](../docs/standards/TESTING.md)
- [Chỉ mục tài liệu](../docs/README.md)
