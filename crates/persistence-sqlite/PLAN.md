# Module plan: SQLite Persistence

## Mục tiêu

Lưu cache nội dung, event log, snapshot, kết quả và sync checkpoint an toàn trên máy local.

## Work packages

### 02.01 — Schema và migrations

- [x] Tạo migrations cho settings, content package, session, round, event, answer, result, leaderboard, voice job và snapshot.
- [x] Unique index `(platform, event_id)`.
- [x] Index `(round_id, platform_user_id)`.
- [x] Migration có rollback test.

Chi tiết và nghiệm thu: [02.01 — Schema/migrations](./plans/01-schema-migrations.md). Crate có 2 migration và 14 test. Toàn bộ Rust workspace: 166 test đạt; fmt và Clippy `-D warnings` sạch. Quyết định: [ADR 0005](../../docs/decisions/0005-sqlite-event-log-snapshot.md).

### 02.02 — Repository adapters

- [ ] Implement repository trait do domain/application định nghĩa.
- [ ] Transaction cho result + leaderboard + event log.
- [ ] Không để SQL type rò vào domain.

### 02.03 — Snapshot và event log

- [ ] Append-only event writer.
- [ ] Snapshot checksum.
- [ ] Load snapshot gần nhất và replay tail events.

### 02.04 — Retention và privacy

- [ ] Cấu hình thời gian giữ raw comments.
- [ ] Job xóa dữ liệu hết hạn theo batch.
- [ ] Export/delete local data.

## Nghiệm thu

- Crash giữa transaction không tạo half-result.
- Migration chạy được trên database mới và database fixture cũ.
- Secrets không lưu plaintext trong SQLite.

02.01 đã kiểm database mới, fixture v1, rollback/reapply, lỗi giữa migration và reopen. Transaction result/leaderboard/event log, crash/replay nghiệp vụ và enforcement payload không chứa secrets sẽ được nghiệm thu ở 02.02–02.04; module chưa hoàn tất.

## Tài liệu liên quan

- [Game Engine plan](../game-engine/PLAN.md)
- [SQLite README](./README.md)
- [Rust standards](../../docs/standards/RUST.md)
- [Module dependencies](../../docs/architecture/MODULE_DEPENDENCIES.md)
- [Troubleshooting map](../../docs/operations/TROUBLESHOOTING_MAP.md)
