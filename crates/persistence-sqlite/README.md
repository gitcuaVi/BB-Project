# SQLite persistence

Work package 02.01 cung cấp schema và migrations local; 02.02 cung cấp repository kết quả vòng; 02.03 cung cấp snapshot/checksum và replay settled session. `LocalDatabase::open(path)` tạo/nâng cấp database; `in_memory()` dùng cho test. Connection nằm trong adapter, không lộ SQL type vào domain. Retention/export/delete workflow (02.04) chưa triển khai.

## Repository kết quả vòng

Import `live_quiz_domain::repository::{RoundResultRepository, RoundSettlement}`. Engine tạo settlement từ `RoundResult` và `Leaderboard` đã apply vòng, rồi gọi `database.commit_round(&settlement)`. Adapter ghi result, thay projection leaderboard và append receipt version 1 trong cùng transaction IMMEDIATE. `round_result(session_id, round_id)` đọc và validate type domain; không trả JSON/SQL row cho caller.

Retry cùng nội dung trả `AlreadyCommitted`; nội dung khác trả `PersistenceError::SettlementConflict`. Retry vòng cũ không ghi đè leaderboard vòng mới. Settlement mới phải chứa đúng tập round đã commit cộng round hiện tại; Engine gửi tuần tự theo session. Adapter không tính điểm hoặc chuyển round state.

Event receipt `round_result_committed` dành `event_id=round_id` trong session, sequence được cấp dưới write lock. Shared append-only writer kiểm sequence và coverage result/receipt trong transaction. Payload là settlement typed chứa cả snapshot leaderboard để giữ join order; không nhận raw JSON/comment/token. `occurred_at` UTC là audit metadata. Xem [ADR 0010](../../docs/decisions/0010-atomic-round-settlement.md).

## Snapshot và recovery

Import `live_quiz_domain::recovery::SessionRecoveryRepository` và `live_quiz_domain::ids::ClockEpochId`. `database.checkpoint_session(&session_id, &clock_epoch_id)` tạo snapshot từ dữ liệu đã persist; lặp cùng head/epoch trả `CheckpointWrite::AlreadyStored`. Snapshot append-only có SHA-256 của toàn bộ envelope JSON gồm version/session/cursor/clock epoch và state.

`database.recover_session(&session_id)` trả `RecoveryReport`: `state` là result/leaderboard sau replay, `snapshot` là bản nền đã chọn, `rejected_snapshots` ghi version và lý do loại từng snapshot mới hơn bị lỗi. Reader dùng một transaction nhất quán; thử snapshot mới nhất trước, fallback bản cũ hoặc full journal. Consumer phải xử lý diagnostic; không có log chứa payload/participant metadata.

Recovery kiểm checksum, metadata, schema version, sequence liên tục, session/round ID, tập applied rounds và đối chiếu result projection. Không skip unknown event/version hoặc missing tail; trả `PersistenceError` có kiểu/context. Mỗi payload event/snapshot giới hạn 16 MiB; reader chặn JSON quá cỡ trước materialize, snapshot quá cỡ có fallback, event quá cỡ là lỗi.

Hiện chỉ hỗ trợ receipt `round_result_committed` v1. Recovery khôi phục projection các vòng đã chốt, giữ join order/previous ranks/tie-break; không chấm lại, chuyển state live, tự resume timer hoặc thay đổi SQL projection. Clock epoch được giữ để Engine xử lý restart tại 03.05; không serialize `Instant`. Không có public raw append/update/delete API. Xem [02.03](./plans/03-snapshot-event-log.md) và [ADR 0011](../../docs/decisions/0011-settled-session-recovery.md).

## Schema

| Version | Bảng | Ý nghĩa |
|---|---|---|
| 1 | `app_settings`, `cloud_accounts`, `devices` | Cấu hình cụ thể, opaque ID và tham chiếu credential vault |
| 1 | `content_packages`, `game_packs`, `questions` | Cache version nội dung và câu hỏi theo package |
| 1 | `live_sessions`, `rounds` | Session pin package; round gắn question của package đó |
| 1 | `platform_events`, `answers` | Dedup metadata và kết quả đánh giá do domain cung cấp; không lưu raw chat |
| 1 | `round_results`, `leaderboard_entries`, `voice_jobs` | Result/leaderboard có repository 02.02; voice workflow triển khai theo consumer |
| 2 | `event_log`, `snapshots`, `sync_checkpoints` | Sequence theo session, snapshot/checksum và cursor theo device/feed |

- `platform_events_dedup`: unique `(platform, event_id)`, kể cả event bị gửi lại ở session khác trong khi bản ghi cũ còn được giữ.
- `answers_round_user`: `(round_id, platform_user_id)` cho tra cứu đáp án; identity vẫn bao gồm platform. Không có unique theo user/round vì policy cho phép nhiều lần trả lời thuộc domain.
- Foreign keys chặn answer dùng event của session khác, round dùng question của package chưa pin, và xóa content package đang được session tham chiếu.
- State enum, JSON object, số điểm/thời gian và checksum có ràng buộc cấu trúc; các quy tắc đúng/sai, chuyển state và kiểm chữ ký vẫn thuộc owner tương ứng.
- Mốc monotonic lưu số ms kèm `clock_epoch_id`; chỉ được so trong cùng clock epoch. Recovery khi đổi runtime thuộc Engine.
- `schema_migrations` giữ version, tên và nguyên văn up/down SQL. `.gitattributes` cố định LF cho migrations và fixture để journal ổn định giữa Windows/Linux.

## Migration và độ bền

Connection bật foreign keys, busy timeout 5 giây, WAL (file database) và `synchronous=FULL`. In-memory database dùng journal `memory` của SQLite.

Mỗi lần gọi migration chạy trong một transaction IMMEDIATE. Journal và toàn bộ schema thay đổi cùng commit/rollback. Gọi lại version hiện tại là no-op sau khi kiểm lịch sử. Database không có lịch sử nhưng đã chứa bảng, journal thiếu/sai hoặc version mới hơn binary đều bị từ chối bằng `PersistenceError` có kiểu và source error.

`migrate_to(target)` là thao tác bảo trì rõ ràng; target thấp hơn sẽ bỏ bảng và dữ liệu tương ứng. `open()` chỉ nâng cấp. Backup/ủy quyền cho thao tác bảo trì database thực nằm ở caller. SQLite này không mã hóa: token/API key phải ở credential vault; event/snapshot payload phải được lọc trước khi repository ghi.

## Chạy kiểm thử

Từ repository root:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo test --workspace --locked
```

Bundled SQLite cần C compiler. Trên Windows GNU có thể dùng [w64devkit](https://github.com/skeeto/w64devkit), thêm thư mục `bin` vào `PATH` của process và đặt `CC=gcc`, `AR=ar`. Toolchain portable dùng cho kiểm thử local nằm dưới `target/tooling`, không đưa vào Git. Nếu dùng linker LLVM có sẵn trong Rust, xem [hướng dẫn Windows GNU](../../contracts/validators/rust/README.md#windows-gnu).

Fixture `tests/fixtures/schema-v1.sql` là bản SQL cố định của schema v1, journal và session mẫu để kiểm nâng cấp. Nó chứa placeholder JSON tối thiểu nhằm kiểm storage/migration, không phải content package hợp lệ để activate. Không sinh lại fixture khi sửa migration; thêm migration mới nếu đã phát hành.

41 test bao gồm database mới, reopen file, fixture v1, down/up, rollback khi lỗi giữa migration, journal drift/gap/newer version, unmanaged database, unique/index query plan, foreign key, CHECK, cascade và cấu hình durability; cùng atomic settlement, retry/stale/conflict, snapshot checksum/fallback, replay, concurrent writer/checkpoint và subprocess crash trước commit. CI `rust` tự chạy crate này qua workspace. Domain có thêm 6 test recovery, gồm property replay 250 seed ở đầu/giữa/cuối journal.

## Dependency

- `rusqlite` 0.40.2, `default-features=false`, `bundled`: adapter SQLite đồng bộ, cùng engine/feature trên các máy; không thêm dependency SQL vào domain. Lock hiện dùng SQLite 3.53.2; test giữ minimum 3.51.3 để tránh dải lỗi WAL-reset, theo [ADR 0005](../../docs/decisions/0005-sqlite-event-log-snapshot.md).
- `live-quiz-domain`: implement port phía core, dùng kết quả/leaderboard đã validate; không đảo dependency.
- `serde_json`: encode/decode settlement/result typed trong adapter, đồng thời kiểm vocabulary schema SQL trong test.
- `sha2` 0.10.9: SHA-256 cho snapshot envelope, chỉ dùng ở adapter; xem [ADR 0011](../../docs/decisions/0011-settled-session-recovery.md).
- `tempfile` chỉ cho test: reopen, concurrent connections và crash recovery trên file thật.

## Tài liệu liên quan

- [Module plan](./PLAN.md)
- [02.01 Schema/migrations](./plans/01-schema-migrations.md)
- [02.02 Repository adapters](./plans/02-repository-adapters.md)
- [02.03 Snapshot/event log](./plans/03-snapshot-event-log.md)
- [ADR 0011](../../docs/decisions/0011-settled-session-recovery.md)
- [ADR 0010](../../docs/decisions/0010-atomic-round-settlement.md)
- [ADR 0005](../../docs/decisions/0005-sqlite-event-log-snapshot.md)
- [Module dependencies](../../docs/architecture/MODULE_DEPENDENCIES.md)
- [Game Engine recovery](../game-engine/plans/05-recovery.md)
