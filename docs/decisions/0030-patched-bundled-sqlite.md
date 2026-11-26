# 0030 — SQLite bundled có bản vá và Rust tối thiểu 1.89

## Bối cảnh

Audit của [16.01a](../../infrastructure/plans/01-ci-security.md) phát hiện [RUSTSEC-2026-0459](https://rustsec.org/advisories/RUSTSEC-2026-0459) trong SQLite bundled của `libsqlite3-sys` 0.38.2.

## Quyết định

- Dùng `rusqlite` 0.41 với feature `bundled`. `libsqlite3-sys` từ 0.39 đưa SQLite đã vá vào cùng binary local trên Windows và môi trường CI.
- Khai báo Rust tối thiểu 1.89 cho workspace theo yêu cầu build của `rusqlite` 0.41.
- Kiểm các migration, replay, crash recovery và load test với binary SQLite đã cập nhật.

Kiểm `cargo check --workspace --all-targets --all-features --locked` trên Windows GNU với Rust 1.89.0 đã đạt. Bộ hồi quy Rust workspace trên stable đã đạt.

## Tài liệu liên quan

- [ADR 0005](./0005-sqlite-event-log-snapshot.md)
- [SQLite Persistence](../../crates/persistence-sqlite/PLAN.md)
- [CI và kiểm tra dependency](../../infrastructure/plans/01-ci-security.md)
