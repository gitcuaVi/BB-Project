# Module plan: Contracts

## Mục tiêu

Định nghĩa hợp đồng dữ liệu có version để Rust, TypeScript và PHP giao tiếp mà không tự diễn giải khác nhau.

## Work packages

1. [Platform Event](./plans/01-platform-event.md)
2. [Game Command](./plans/02-game-command.md)
3. [Game Snapshot và Overlay Delta](./plans/03-game-state.md)
4. [Cloud Sync](./plans/04-cloud-sync.md)
5. [x] [Voice audio và playback ACK](./plans/05-voice-playback.md) — prerequisite trích từ 10.04 để mở 05.01c/07.05.
6. [x] [Emergency voice mute contract](./plans/06-emergency-voice-mute.md) — 00.06 schema/fixture/SDK/OpenAPI và implementation 05.05/Overlay đã nghiệm thu tự động.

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
- [x] Rust/TypeScript/PHP validate cùng kết quả: 364 fixture trên 44 schema top-level khớp `expected_valid`.
- [x] CI phát hiện breaking change không tăng major version: `npm run check:compat` + [compat/released-schemas.json](./compat/released-schemas.json).

Generated types thuộc work package [13.01 contracts-ts](../packages/PLAN.md), không thuộc điều kiện đóng module này.

00.05 hoàn tất (2026-11-20): thêm bounded WAV artifact/manifest và playback ACK contract, OpenAPI local voice, 35 JSON fixtures + silence WAV golden và regenerate consumer SDK trong cùng commit. 944 TypeScript contract tests, 89 SDK tests/typecheck/drift, 5 Rust validator tests; Rust/PHP/Ajv khớp 340 fixture/41 schema, compatibility gate sạch. Không sửa schema đã phát hành hoặc triển khai Voice/Local API consumers. Xem [ADR 0020](../docs/decisions/0020-voice-playback-contract.md).

00.06 hoàn tất contract: thêm voice-mute-command/state/result, 24 fixtures và OpenAPI endpoint control độc lập. 364 fixtures/44 schema khớp Ajv/Rust/PHP, 1003 contract TS tests và 96 SDK tests pass; generated drift/typecheck/compatibility gate đạt. Không đổi game-command/game-state v1. Xem [normative behavior](./events/voice-mute.v1.md).

## Kết quả validator đa ngôn ngữ

- Rust validator tại `contracts/validators/rust`, chạy bằng `cargo run -p live-quiz-contract-validator --locked`. Đọc schema/fixture local, đăng ký `$id` cho cả shared và top-level, bật `format`, tắt HTTP/file retrieval.
- Dependency mới `jsonschema` 0.61.2 chỉ thuộc tool kiểm contract; không thêm vào domain hoặc runtime consumer. Lý do và cách chạy Windows GNU: [Rust validator README](./validators/rust/README.md).
- Điểm chặn toolchain đã giải quyết: `dlltool` của Rust còn cần assembler `as.exe`. Binutils dùng để kiểm thử local nằm trong `target/tooling`; không thay cấu hình máy và không đưa binaries vào Git.
- Kiểm chứng: 152 test Rust workspace, `cargo fmt --all --check`, Clippy với `-D warnings`; 856 test TypeScript; validator Rust và PHP đều khớp 305 fixture/39 schema. Gate tương thích contract đạt.
- 5 test của validator bao gồm đối chiếu fixture, format và `$ref`, tên schema có version, metadata fixture/mismatch và từ chối retrieval ngoài registry. CI `rust` chạy lại khi schema, fixture hoặc validator đổi.

## Tài liệu liên quan

- [Chỉ mục triển khai](../IMPLEMENTATION_INDEX.md)
- [Contract rules](../docs/architecture/CONTRACT_RULES.md)
- [Testing standards](../docs/standards/TESTING.md)
- [Chỉ mục tài liệu](../docs/README.md)
