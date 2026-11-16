# 02.01 — Schema và migrations

## Phạm vi

- Crate SQLite và cấu hình connection; chưa có repository nghiệp vụ (02.02), replay/checksum snapshot (02.03) hoặc job retention (02.04).
- Migration 1: settings, account/device metadata, content package/game pack/question, session/round, platform event, answer/result/leaderboard và voice job.
- Migration 2: event log, snapshot và sync checkpoint.
- Unique `(platform, event_id)`; index answer `(round_id, platform_user_id)`; foreign key bảo đảm round/question/event cùng session và package đã pin.
- Credential chỉ lưu tham chiếu vault. Không có cột raw token hoặc raw chat trong schema ban đầu.

## Công việc

- [x] Migration up/down chạy nguyên tử, lặp lại an toàn.
- [x] Kiểm tra version liên tục và nội dung migration đã áp dụng; từ chối database mới hơn binary hoặc không có lịch sử hợp lệ.
- [x] Test database mới, fixture schema v1, downgrade/reapply, lỗi giữa migration và reopen file.
- [x] Test unique index, foreign key, CHECK constraints và cấu hình durability.
- [x] Cập nhật CI, module plan và ADR 0005.

## Nghiệm thu

- Nâng cấp fixture v1 giữ nguyên nội dung và session đã pin.
- Migration lỗi không lưu nửa schema hoặc version journal dở dang.
- Rollback chỉ được gọi rõ ràng tới version đích; mở database không tự downgrade.
- Domain không nhận dependency SQL và schema không tự quyết định chuyển state/chấm điểm.

## Kết quả

- `LocalDatabase` giữ connection private, mở file/in-memory và cung cấp migration tới version đích rõ ràng. Lỗi có kiểu và source.
- 16 bảng nghiệp vụ qua 2 migration; journal `schema_migrations` giữ SQL nguồn để chặn drift. SQL/fixture cố định LF qua `.gitattributes`.
- Fixture v1 giữ nguyên package/session/round/event qua nâng cấp và reopen. Migration 2 bị gây lỗi sau khi tạo `event_log` thì cả bảng mới và journal rollback; bỏ collision và mở lại nâng cấp thành công.
- Regression test tái hiện lỗi nhận diện unmanaged schema với tên gần `sqlite_*`/journal rỗng đã fail trước sửa và pass sau sửa.
- 14 test SQLite; toàn bộ workspace 166 test, fmt và Clippy `-D warnings` đạt. Vocabulary event/voice đối chiếu trực tiếp JSON Schema contract; không thay contract.
- Dependency: `rusqlite` 0.40.2 + SQLite bundled 3.53.2; `tempfile`/`serde_json` chỉ dùng test. C compiler portable đã kiểm SHA-256, nằm trong `target/tooling`; không sửa cấu hình máy.
- Chưa có runtime repository, replay, checksum verification hoặc job retention; giữ đúng scope 02.01.

## Tài liệu liên quan

- [SQLite module plan](../PLAN.md)
- [ADR 0005](../../../docs/decisions/0005-sqlite-event-log-snapshot.md)
- [Module dependencies](../../../docs/architecture/MODULE_DEPENDENCIES.md)
- [Rust standards](../../../docs/standards/RUST.md)
