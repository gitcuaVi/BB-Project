# SQLite persistence

Work package 02.01 cung cấp schema/migrations local; 02.02 cung cấp repository kết quả vòng; 02.03 cung cấp snapshot/checksum và replay; 02.04 cung cấp retention, history export và logical deletion. `LocalDatabase::open(path)` tạo/nâng cấp database; `in_memory()` dùng cho test. Connection nằm trong adapter, không lộ SQL type vào domain.

## Repository kết quả vòng

Import `live_quiz_domain::repository::{RoundResultRepository, RoundSettlement}`. Engine tạo settlement từ `RoundResult` và `Leaderboard` đã apply vòng, rồi gọi `database.commit_round(&settlement)`. Adapter ghi result, thay projection leaderboard và append receipt version 1 trong cùng transaction IMMEDIATE. `round_result(session_id, round_id)` đọc và validate type domain; không trả JSON/SQL row cho caller.

Retry cùng nội dung trả `AlreadyCommitted`; nội dung khác trả `PersistenceError::SettlementConflict`. Retry vòng cũ không ghi đè leaderboard vòng mới. Settlement mới phải chứa đúng tập round đã commit cộng round hiện tại; Engine gửi tuần tự theo session. Adapter không tính điểm hoặc chuyển round state.

Event receipt `round_result_committed` dành `event_id=round_id` trong session, sequence được cấp dưới write lock. Shared append-only writer kiểm sequence và coverage result/receipt trong transaction. Payload là settlement typed chứa cả snapshot leaderboard để giữ join order; không nhận raw JSON/comment/token. `occurred_at` UTC là audit metadata. Xem [ADR 0010](../../docs/decisions/0010-atomic-round-settlement.md).

## Snapshot và recovery

Import `live_quiz_domain::recovery::SessionRecoveryRepository` và `live_quiz_domain::ids::ClockEpochId`. `database.checkpoint_session(&session_id, &clock_epoch_id)` tạo snapshot từ dữ liệu đã persist; lặp cùng head/epoch trả `CheckpointWrite::AlreadyStored`. Snapshot append-only có SHA-256 của toàn bộ envelope JSON gồm version/session/cursor/clock epoch và state.

`database.recover_session(&session_id)` trả `RecoveryReport`: `state` là result/leaderboard sau replay, `snapshot` là bản nền đã chọn, `rejected_snapshots` ghi version và lý do loại từng snapshot mới hơn bị lỗi. Reader dùng một transaction nhất quán; thử snapshot mới nhất trước, fallback bản cũ hoặc full journal. Consumer phải xử lý diagnostic; không có log chứa payload/participant metadata.

Recovery kiểm checksum, metadata, schema version, sequence liên tục, session/round ID, tập applied rounds và đối chiếu result projection. Không skip unknown event/version hoặc missing tail; trả `PersistenceError` có kiểu/context. Mỗi payload event/snapshot giới hạn 16 MiB; reader chặn JSON quá cỡ trước materialize, snapshot quá cỡ có fallback, event quá cỡ là lỗi.

Recovery result 02.03 chỉ hỗ trợ receipt `round_result_committed` v1. Nó khôi phục projection các vòng đã chốt, giữ join order/previous ranks/tie-break; không chấm lại, chuyển state live, tự resume timer hoặc thay đổi SQL projection. Clock epoch được giữ để Engine xử lý restart tại 03.05; không serialize `Instant`. Không có public raw append/update/delete API. Xem [02.03](./plans/03-snapshot-event-log.md) và [ADR 0011](../../docs/decisions/0011-settled-session-recovery.md).

## Session lifecycle adapter (consumer 03.01)

`LocalDatabase` implement `live_quiz_game_engine::SessionStore`; `SessionEngine::open(database)` sở hữu adapter trên persistence worker. Core Engine quyết định state/pin/registry, adapter chỉ load ready pack và persist metadata/audit/final snapshot trong transaction IMMEDIATE. Start kiểm lại ready pack/metadata, không thay thế signature/entitlement/preflight của sync/application owner.

Migration 4 thêm lifecycle stream `session_audit` với command receipt/revision/checksum và `session_final_snapshots` cho Complete/Abort. Stream này tách settlement `event_log`, không thay reducer 02.03. Reader replay lifecycle theo revision, validate event/state/pin/registry, metadata SQL và final snapshot; thiếu/hỏng/version lạ là lỗi. Engine không load legacy unfinished session thiếu audit như một phiên mới.

DB guard chặn concurrent starts, CAS revision chặn stale Engine; concurrent retry trả event gốc và `was_replayed`, kể cả receive time khác nhau. Engine chỉ publish state sau commit. Final snapshot luôn ghi nguyên tử cùng audit/metadata, kể cả abort zero-round; test SQL failure/process exit tại metadata/audit/final đều rollback và retry được.

Participant registration giữa lifecycle transitions còn volatile trong 03.01, được checkpoint khi transition/final. Không tự resume timer/audio; round runtime và unified recovery thuộc 03.02–03.05. Retention/delete/reset cascade lifecycle tables. History export 02.04 vẫn là settled-history profile, chưa xuất control audit/registry. Xem [Engine README](../game-engine/README.md) và [ADR 0013](../../docs/decisions/0013-session-lifecycle-engine.md).

## Round runtime adapter (consumer 03.02)

`LocalDatabase` implement thêm `RoundStore`. Migration 5 tạo `round_audit` với sequence theo session, lifecycle revision, checksum và durable command receipt. Reader validate contiguous journal, pinned question, transition/deadline, round/voice projection và settlement recovery ledger. Load merge checkpoint vòng mới hơn lifecycle snapshot; lifecycle/round CAS chặn stale writer và retry trả receipt gốc.

Một transaction IMMEDIATE ghi round projection, Domain settlement/result/leaderboard/receipt, voice job queued và round audit trước khi Engine publish announcing. Settlement writer 02.02 được tách để dùng cùng outer transaction; receipt/event_log 02.03 giữ nguyên format. Voice completion/timeout chỉ đổi voice/round state, không sửa result. Abort ghi round stop cùng lifecycle audit/final snapshot nguyên tử, giữ điểm đã commit.

Raw answer chỉ buffer memory trong core, không lưu SQLite. Restart vòng dở không tự resume hoặc score từ buffer rỗng; Engine chỉ cho skip/abort an toàn, workflow recovery đầy đủ ở 03.05. Retention/delete/reset cascade round_audit; history export vẫn là allowlist settled results, không xuất control/round journal. Xem [03.02](../game-engine/plans/02-round-state.md) và [ADR 0014](../../docs/decisions/0014-round-runtime-monotonic.md).

## Event identity adapter (consumer 03.04)

`LocalDatabase` implement `EventDedupStore` do Engine sở hữu. Claim allowlist chỉ session/revision/round cursor, platform/event ID/type, epoch và receive ms; không có raw text, participant metadata, extensions hoặc payload hash. Transaction IMMEDIATE guard owner active/paused và current lifecycle/round cursors, rồi insert platform_events với ON CONFLICT(platform,event_id) DO NOTHING. Trả Claimed/Duplicate; first-writer-wins, cross-platform ID độc lập. Tái sử dụng schema/index migration 1, không có migration mới.

Ingestion claim trước dispatch, store failure giữ queue để retry; duplicate không tạo answer/effect lại dù reconnect có timestamp/payload khác. Claim không phải durable answer recovery: crash sau claim trước memory admission có thể mất answer; restart vòng dở vẫn recovery-required, chỉ safe skip/abort. Command registry tái sử dụng accepted session/round receipts; optional round expected-state guard nằm trong checksum/fingerprint, JSON guard None giữ tương thích v1.

Không expire riêng identity/receipt khi active/paused. Retention/manual delete/reset xóa cùng terminal owner session qua FK cascade; sau deletion ID có thể dùng lại. Không purge tự động trong adapter/core. History export giữ allowlist settled results, không xuất dedup metadata. Xem [03.04](../game-engine/plans/04-command-idempotency.md), [ADR 0016](../../docs/decisions/0016-durable-event-idempotency.md).

## Runtime recovery adapter (consumer 03.05)

`LocalDatabase` implement `RuntimeRecoveryStore`; `SessionEngine::restore(database)` nhận một report từ read transaction nhất quán. Migration 6 thêm append-only runtime_snapshots với lifecycle/round cursor, version/checksum và payload tối đa 16 MiB. Session/round transitions ghi snapshot cùng transaction với projection/journal/result/voice/final snapshot. Periodic checkpoint kiểm current cursor và registry extension zero-score; head giống checksum là no-op, stale writer bị reject.

Reader kiểm authoritative journals/projections trước khi chọn snapshot, verify candidate với journal prefix rồi replay tail theo lifecycle revision N trước round events tạo dưới N. Snapshot mới lỗi có diagnostic/fallback bản cũ rồi full journal; journal thiếu/hỏng không bị snapshot che. Replay streaming giữ một state; vẫn validate prefix/journal đầy đủ, chưa tối ưu fast-start. SQLite errors propagate. Raw answers/ingress queue không nằm trong snapshot.

Engine Continue explicit ghi RoundStopped/RecoveryContinued: unscored → idle skipped không award, announcing → showing_result/cancelled voice giữ result/leaderboard. Safely terminate dùng atomic Abort recovery_terminated. Không tự resume old timer/audio, không chấm từ buffer rỗng. Retention/delete/reset cascade runtime_snapshots; history export vẫn là settled-result allowlist, không xuất runtime payload chứa Question/answer. Xem [03.05](../game-engine/plans/05-recovery.md), [ADR 0017](../../docs/decisions/0017-runtime-snapshot-recovery.md).

## Retention và privacy

`privacy::RetentionPolicy::new(raw_comment_hours, completed_session_hours)` validate cấu hình; `retention_policy()` đọc và `set_retention_policy(policy)` lưu idempotent. Raw-comment window mặc định 0, tối đa 8760 giờ; hiện không có raw-comment table/writer, nên đặt khác 0 không bật lưu chat. Session window mặc định 720 giờ (30 ngày), tối đa 87600 giờ; 0 nghĩa hết hạn ngay khi đã kết thúc.

`purge_expired_sessions(RetentionTime::from_unix_seconds(utc_seconds)?, RetentionBatchSize::new(10)?)` chạy một batch 1–100 phiên trong transaction IMMEDIATE. Caller inject UTC và gọi batch trên persistence worker; có thể dừng giữa các batch khi `has_more_expired_sessions` còn true. Chỉ xóa completed/aborted có ended_at parse được và ≤ cutoff, giữ active/paused, timestamp tương lai/không parse được. Xóa cả session/children qua FK, không cắt riêng event/snapshot để replay phiên còn giữ vẫn đúng. Raw-comment window không thay thế session retention.

`export_local_data(path)` xuất history JSON nội bộ version 1 từ một read transaction nhất quán: policy, session metadata, version nội dung đã pin và result/leaderboard đã validate. Không dump SQL/account/device/vault references, manifest/question JSON tùy ý hoặc raw platform payload. Đây là history export, không phải full database backup/import. Stream từng session vào temporary file cùng thư mục, flush/sync rồi publish no-clobber; lỗi không để file đích dở dang và không ghi đè file có sẵn. `ExportSummary` trả số session và số snapshot bị reject/fallback. Journal lỗi làm toàn bộ export thất bại, không bỏ qua session.

`delete_local_session(&session_id)` trả `Deleted`/`AlreadyAbsent`; từ chối active/paused với `SessionInUse`. `delete_all_local_data()` từ chối khi có phiên đang dùng, rồi xóa history/cache/account/device/checkpoint và reset settings về defaults trong một transaction; schema/migration journal vẫn giữ. Các thao tác này không tự kết thúc phiên, xóa OS vault credentials, cloud data hoặc file export/backup. Caller phải kết thúc phiên qua Engine trước khi reset.

Connection bật `secure_delete=ON`; logical deletion vẫn chịu vòng đời WAL/readers, filesystem backups và media, không cam kết forensic erasure. Không chạy retention job trên database thật trong quá trình kiểm thử; tests dùng database tạm. Xem [02.04](./plans/04-retention-privacy.md) và [ADR 0012](../../docs/decisions/0012-local-retention-privacy.md).

## Schema

| Version | Bảng | Ý nghĩa |
|---|---|---|
| 1 | `app_settings`, `cloud_accounts`, `devices` | Cấu hình cụ thể, opaque ID và tham chiếu credential vault |
| 1 | `content_packages`, `game_packs`, `questions` | Cache version nội dung và câu hỏi theo package |
| 1 | `live_sessions`, `rounds` | Session pin package; round gắn question của package đó |
| 1 | `platform_events`, `answers` | Dedup metadata và kết quả đánh giá do domain cung cấp; không lưu raw chat |
| 1 | `round_results`, `leaderboard_entries`, `voice_jobs` | Result/leaderboard có repository 02.02; voice workflow triển khai theo consumer |
| 2 | `event_log`, `snapshots`, `sync_checkpoints` | Sequence theo session, snapshot/checksum và cursor theo device/feed |
| 3 | Policy và index | `app_settings.completed_session_retention_hours`, partial index `live_sessions_retention` |
| 4 | `session_audit`, `session_final_snapshots` | Lifecycle revision/receipt/checksum và terminal snapshot, cascade theo live_sessions |
| 5 | `round_audit` | Round sequence/receipt/checksum liên kết lifecycle revision và round projection |
| 6 | `runtime_snapshots` | Runtime checkpoint version/checksum, causal lifecycle/round cursor, cascade theo owner session |
| 7 | `package_assets` | Byte tài nguyên của gói đã xác minh, khóa theo package và asset ID |
| 8 | `catalog_source`, `catalog_cursors`, `catalog_versions` | Cloud origin của cache, cursor theo thiết bị và metadata cùng trạng thái từng version |
| 9 | `app_settings.selected_package_id` | Package đã cài được chọn cho phiên mới |

`settings::PublicSettings` (08.04b) đọc/ghi `audio_volume_percent` và hai cửa sổ retention trong `app_settings` bằng một `UPDATE`; không có bảng khóa tự do nên secret không có chỗ lưu.

- `platform_events_dedup`: unique `(platform, event_id)`, kể cả event bị gửi lại ở session khác trong khi bản ghi cũ còn được giữ.
- `answers_round_user`: `(round_id, platform_user_id)` cho tra cứu đáp án; identity vẫn bao gồm platform. Không có unique theo user/round vì policy cho phép nhiều lần trả lời thuộc domain.
- Foreign keys chặn answer dùng event của session khác, round dùng question của package chưa pin, và xóa content package đang được session tham chiếu.
- State enum, JSON object, số điểm/thời gian và checksum có ràng buộc cấu trúc; các quy tắc đúng/sai, chuyển state và kiểm chữ ký vẫn thuộc owner tương ứng.
- Mốc monotonic lưu số ms kèm `clock_epoch_id`; chỉ được so trong cùng clock epoch. Recovery khi đổi runtime thuộc Engine.
- `schema_migrations` giữ version, tên và nguyên văn up/down SQL. `.gitattributes` cố định LF cho migrations và fixture để journal ổn định giữa Windows/Linux.

## Migration và độ bền

Connection bật foreign keys, secure deletion, busy timeout 5 giây, WAL (file database) và `synchronous=FULL`. In-memory database dùng journal `memory` của SQLite.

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

117 test SQLite gồm các kiểm tra 02.01–02.04, 13 lifecycle, 16 round, 11 idempotency và 17 runtime recovery integration tests. Bao phủ migration up/down/failure, fixture v1, atomic settlement/recovery/privacy, session/round pin/replay/receipt, concurrent starts/Prepare/event claim retries/stale Engine, snapshot fallback/score forgery/missing journal, safe continue/terminate và subprocess crash trước commit. Fixture export v1 giữ ổn định format history nội bộ. CI `rust` tự chạy crate này qua workspace; tổng Rust workspace 315 test đạt, gồm 40 test Engine với lifecycle replay 250 seed, round replay 200 seed và ingestion fixture/burst tests.

## Dependency

- `rusqlite` 0.40.2, `default-features=false`, `bundled`: adapter SQLite đồng bộ, cùng engine/feature trên các máy; không thêm dependency SQL vào domain. Lock hiện dùng SQLite 3.53.2; test giữ minimum 3.51.3 để tránh dải lỗi WAL-reset, theo [ADR 0005](../../docs/decisions/0005-sqlite-event-log-snapshot.md).
- `live-quiz-domain`: implement port phía core, dùng kết quả/leaderboard đã validate; không đảo dependency.
- `live-quiz-game-engine`: implement `SessionStore`/`RoundStore`/`EventDedupStore` do core sở hữu; Engine không import SQLite. 03.04 không thêm dependency. Xem [ADR 0013](../../docs/decisions/0013-session-lifecycle-engine.md), [ADR 0014](../../docs/decisions/0014-round-runtime-monotonic.md), [ADR 0016](../../docs/decisions/0016-durable-event-idempotency.md).
- `serde_json`: encode/decode settlement/result typed trong adapter, đồng thời kiểm vocabulary schema SQL trong test.
- `sha2` 0.10.9: SHA-256 cho snapshot envelope, chỉ dùng ở adapter; xem [ADR 0011](../../docs/decisions/0011-settled-session-recovery.md).
- `tempfile`: runtime export qua temporary file cùng thư mục và no-clobber publication; vẫn dùng cho reopen/concurrency/crash tests. Dependency đã có trong lock, không thêm crate mới.
- `serde`: derive export DTO có allowlist và policy có constructor validation; xem [ADR 0012](../../docs/decisions/0012-local-retention-privacy.md).

## Tài liệu liên quan

- [Module plan](./PLAN.md)
- [02.01 Schema/migrations](./plans/01-schema-migrations.md)
- [02.02 Repository adapters](./plans/02-repository-adapters.md)
- [02.03 Snapshot/event log](./plans/03-snapshot-event-log.md)
- [02.04 Retention/privacy](./plans/04-retention-privacy.md)
- [ADR 0012](../../docs/decisions/0012-local-retention-privacy.md)
- [ADR 0013](../../docs/decisions/0013-session-lifecycle-engine.md)
- [ADR 0011](../../docs/decisions/0011-settled-session-recovery.md)
- [ADR 0010](../../docs/decisions/0010-atomic-round-settlement.md)
- [ADR 0005](../../docs/decisions/0005-sqlite-event-log-snapshot.md)
- [Module dependencies](../../docs/architecture/MODULE_DEPENDENCIES.md)
- [Game Engine recovery](../game-engine/plans/05-recovery.md)
