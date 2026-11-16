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

- [x] Implement repository trait do domain/application định nghĩa.
- [x] Transaction cho result + leaderboard + event log.
- [x] Không để SQL type rò vào domain.

Chi tiết và nghiệm thu: [02.02 — Repository adapters](./plans/02-repository-adapters.md). `RoundResultRepository` lưu/đọc kết quả, projection leaderboard và receipt typed; retry an toàn qua restart. 24 test SQLite và 176 test workspace đạt, fmt/Clippy sạch. Quyết định: [ADR 0010](../../docs/decisions/0010-atomic-round-settlement.md). Repository content/session/answer/voice bổ sung theo consumer; không tạo CRUD tổng quát trong 02.02.

### 02.03 — Snapshot và event log

- [x] Append-only event writer.
- [x] Snapshot checksum.
- [x] Load snapshot gần nhất và replay tail events.

Chi tiết và nghiệm thu: [02.03 — Snapshot và event log](./plans/03-snapshot-event-log.md). Phục hồi settled result/leaderboard qua port core, snapshot SHA-256 và tail replay; fallback có diagnostic, kiểm gap/missing tail và version. 41 test SQLite, 199 test Rust workspace đạt; fmt/Clippy sạch. Quyết định: [ADR 0011](../../docs/decisions/0011-settled-session-recovery.md). State/timer live và transition events thuộc Engine 03.05.

### 02.04 — Retention và privacy

- [ ] Cấu hình thời gian giữ raw comments.
- [ ] Job xóa dữ liệu hết hạn theo batch.
- [ ] Export/delete local data.

## Nghiệm thu

- Crash giữa transaction không tạo half-result.
- Migration chạy được trên database mới và database fixture cũ.
- Secrets không lưu plaintext trong SQLite.

02.01 đã kiểm database mới, fixture v1, rollback/reapply, lỗi giữa migration và reopen. 02.02 kiểm transaction result/leaderboard/event receipt, crash tại ba điểm trước commit, retry sau restart, stale projection và concurrent writer. 02.03 kiểm checksum, replay/fallback, mất event, crash checkpoint và concurrent checkpoint/settlement. Repository chỉ nhận type nghiệp vụ, không có raw JSON/comment/token input. Retention/export/delete còn ở 02.04; module chưa hoàn tất.

## Tài liệu liên quan

- [Game Engine plan](../game-engine/PLAN.md)
- [SQLite README](./README.md)
- [Rust standards](../../docs/standards/RUST.md)
- [Module dependencies](../../docs/architecture/MODULE_DEPENDENCIES.md)
- [Troubleshooting map](../../docs/operations/TROUBLESHOOTING_MAP.md)
