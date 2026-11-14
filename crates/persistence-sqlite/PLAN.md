# Module plan: SQLite Persistence

## Mục tiêu

Lưu cache nội dung, event log, snapshot, kết quả và sync checkpoint an toàn trên máy local.

## Work packages

### 02.01 — Schema và migrations

- [ ] Tạo migrations cho settings, content package, session, round, event, answer, result, leaderboard, voice job và snapshot.
- [ ] Unique index `(platform, event_id)`.
- [ ] Index `(round_id, platform_user_id)`.
- [ ] Migration có rollback test.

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

## Tài liệu liên quan

- [Game Engine plan](../game-engine/PLAN.md)
- [Rust standards](../../docs/standards/RUST.md)
- [Module dependencies](../../docs/architecture/MODULE_DEPENDENCIES.md)
- [Troubleshooting map](../../docs/operations/TROUBLESHOOTING_MAP.md)
