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

- [x] Cấu hình thời gian giữ raw comments.
- [x] Job xóa dữ liệu hết hạn theo batch.
- [x] Export/delete local data.

Chi tiết và nghiệm thu: [02.04 — Retention và privacy](./plans/04-retention-privacy.md). Migration 3 thêm window cho lịch sử terminal session; batch chỉ xóa nguyên phiên đã kết thúc, giữ active/paused. Raw-comment window mặc định 0 và không bật raw storage. Export allowlist qua read transaction và no-clobber publication; delete/reset có guard/idempotency. 60 test SQLite và 218 test Rust workspace đạt; fmt/Clippy sạch. Quyết định: [ADR 0012](../../docs/decisions/0012-local-retention-privacy.md).

## Nghiệm thu

- Crash giữa transaction không tạo half-result.
- Migration chạy được trên database mới và database fixture cũ.
- Secrets không lưu plaintext trong SQLite.

02.01 kiểm database mới, fixture v1, rollback/reapply, lỗi giữa migration và reopen. 02.02 kiểm transaction result/leaderboard/event receipt, crash tại ba điểm trước commit, retry sau restart, stale projection và concurrent writer. 02.03 kiểm checksum, replay/fallback, mất event, crash checkpoint và concurrent checkpoint/settlement. 02.04 kiểm cutoff tới millisecond, cascade, rollback/crash/retry, concurrent batches, export nhất quán/không ghi đè và privacy allowlist. Repository không có input raw JSON/comment/token tùy ý; secrets vẫn nằm trong vault.

Module hoàn tất phạm vi 02.01–02.04 với 3 migrations và 60 test. Scheduler/worker lifecycle, state/timer live, consumer repositories theo command thực và UI export/deletion tích hợp ở Engine/Studio tương ứng; không tự thêm runtime behavior vào adapter.

Consumer 03.01 đã thêm `SessionStore` adapter và migration 4 cho lifecycle audit/final snapshot. Core Engine quyết định transition, adapter giữ metadata/event/final snapshot nguyên tử, CAS revision và single-open-session guard. Replay kiểm checksum/state/pin/projection; retention/delete/reset cascade các bảng mới. Tại mốc 03.01 có 4 migrations, 73 test SQLite và 243 test Rust workspace đạt; xem [03.01](../game-engine/plans/01-session-state.md) và [ADR 0013](../../docs/decisions/0013-session-lifecycle-engine.md). Recovery settlement 02.03 giữ nguyên format/API.

Consumer 03.02 thêm `RoundStore` và migration 5 `round_audit`: round projection/settlement/leaderboard/receipt/voice/audit cùng transaction; Abort commit round stop cùng lifecycle/final snapshot. Writer settlement 02.02 dùng lại outer transaction, không đổi format/API recovery 02.03. Replay có causal lifecycle/round cursor, kiểm journal/projection/result/voice; restart vòng dở chỉ safe skip/abort, không chấm từ buffer rỗng. Không lưu raw answer. Hiện có 5 migrations, 89 test SQLite và 272 test Rust workspace đạt; fmt/Clippy sạch. Xem [03.02](../game-engine/plans/02-round-state.md) và [ADR 0014](../../docs/decisions/0014-round-runtime-monotonic.md).

Consumer 03.04 thêm EventDedupStore adapter dùng bảng/index platform_events có sẵn, không đổi schema/migration. Metadata-only claim có CAS lifecycle/round cursor trước dispatch; command registry tái sử dụng accepted receipts hiện có. Retention/manual delete/reset cascade receipt và identity theo terminal owner session; không TTL riêng giữa active/paused. Thêm 11 integration tests; hiện có 100 test SQLite và 298 test Rust workspace đạt, fmt/Clippy sạch. Xem [03.04](../game-engine/plans/04-command-idempotency.md), [ADR 0016](../../docs/decisions/0016-durable-event-idempotency.md).

Consumer 03.05 thêm RuntimeRecoveryStore adapter và migration 6 runtime_snapshots: snapshot mỗi transition cùng transaction, periodic checkpoint, causal lifecycle/round replay, diagnostic/fallback snapshot và safe continue/terminate. Authoritative journal/projection vẫn được validate để snapshot không che corruption. Không serialize raw answer/queue; retention cascade snapshot theo terminal owner session. Thêm 17 integration tests; hiện có 6 migrations, 117 test SQLite và 315 test Rust workspace đạt, fmt/Clippy sạch. Xem [03.05](../game-engine/plans/05-recovery.md), [ADR 0017](../../docs/decisions/0017-runtime-snapshot-recovery.md).

Consumer 03.06 dùng journal/transaction hiện có cho `CancelVoice`, không thêm migration hoặc sửa adapter production. Thêm regression test fault injection tại voice/audit/runtime snapshot, rollback và retry sau reopen. SQLite 118 test, toàn workspace 411 test pass (2026-11-25); xem [03.06](../game-engine/plans/06-durable-voice-cancel.md), [ADR 0027](../../docs/decisions/0027-durable-voice-cancel-command.md).

Consumer 03.07 dùng nhiều voice row mỗi round qua schema hiện có; transaction VoiceReplayed ghi job/round epoch/audit/snapshot nguyên tử. Recovery kiểm toàn bộ voice projection theo journal, gồm job trước. Thêm 2 test rollback/reopen/restore/corruption; SQLite 120 test, toàn Rust workspace 420 test pass (2026-11-25), không migration/dependency mới. Xem [ADR 0028](../../docs/decisions/0028-durable-voice-replay.md).

Consumer 05.01d thêm `open_session_image` đọc ảnh trong `package_assets` của gói mà phiên chưa kết thúc đang ghim; không migration mới. Xem [05.01d](../local-api/plans/01d-question-images.md).

## Tài liệu liên quan

- [Game Engine plan](../game-engine/PLAN.md)
- [SQLite README](./README.md)
- [Rust standards](../../docs/standards/RUST.md)
- [Module dependencies](../../docs/architecture/MODULE_DEPENDENCIES.md)
- [Troubleshooting map](../../docs/operations/TROUBLESHOOTING_MAP.md)
