# SQLite persistence

Work package 02.01 cung cấp schema và migrations local. `LocalDatabase::open(path)` tạo/nâng cấp database; `in_memory()` dùng cho test. Connection nằm trong adapter, không lộ SQL type vào domain. Chưa có repository ghi kết quả/leaderboard (02.02), event writer/replay (02.03), hoặc retention/export/delete workflow (02.04).

## Schema

| Version | Bảng | Ý nghĩa |
|---|---|---|
| 1 | `app_settings`, `cloud_accounts`, `devices` | Cấu hình cụ thể, opaque ID và tham chiếu credential vault |
| 1 | `content_packages`, `game_packs`, `questions` | Cache version nội dung và câu hỏi theo package |
| 1 | `live_sessions`, `rounds` | Session pin package; round gắn question của package đó |
| 1 | `platform_events`, `answers` | Dedup metadata và kết quả đánh giá do domain cung cấp; không lưu raw chat |
| 1 | `round_results`, `leaderboard_entries`, `voice_jobs` | Kết quả/điểm/trạng thái bền vững, chưa có repository nghiệp vụ |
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

14 test bao gồm database mới, reopen file, fixture v1, down/up, rollback khi lỗi giữa migration, journal drift/gap/newer version, unmanaged database, unique/index query plan, foreign key, CHECK, cascade và cấu hình durability. CI `rust` tự chạy crate này qua workspace.

## Dependency

- `rusqlite` 0.40.2, `default-features=false`, `bundled`: adapter SQLite đồng bộ, cùng engine/feature trên các máy; không thêm dependency SQL vào domain. Lock hiện dùng SQLite 3.53.2; test giữ minimum 3.51.3 để tránh dải lỗi WAL-reset, theo [ADR 0005](../../docs/decisions/0005-sqlite-event-log-snapshot.md).
- `tempfile` và `serde_json` chỉ cho test: reopen file thật và kiểm vocabulary của schema SQL khớp contract.

## Tài liệu liên quan

- [Module plan](./PLAN.md)
- [02.01 Schema/migrations](./plans/01-schema-migrations.md)
- [ADR 0005](../../docs/decisions/0005-sqlite-event-log-snapshot.md)
- [Module dependencies](../../docs/architecture/MODULE_DEPENDENCIES.md)
- [Game Engine recovery](../game-engine/plans/05-recovery.md)
