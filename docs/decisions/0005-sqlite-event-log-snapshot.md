# 0005 — SQLite event log và snapshot

## Context

Runtime cần dữ liệu local bền vững để chạy khi mất cloud và phục hồi sau restart. Schema phải pin version nội dung theo session, deduplicate platform event và hỗ trợ transaction của result/leaderboard/event log mà không đưa SQL vào domain.

## Decision

- `persistence-sqlite` sở hữu SQLite, dùng `rusqlite` 0.40.2 với SQLite bundled 3.53.2 (lock hiện tại). Giữ dependency tương thích Rust 1.85 của workspace; C compiler cần khi build bundled SQLite. Không thêm SQL dependency vào domain.
- Giữ SQLite ở minimum 3.51.3 trên nhánh version này: các bản trước đó có lỗi WAL-reset khi nhiều connection ghi/checkpoint đồng thời. Xem [SQLite WAL-reset bug](https://sqlite.org/wal.html#walresetbug). Test durability chặn dependency downgrade xuống dải này.
- Connection bật foreign keys, WAL cho file database, synchronous FULL và busy timeout hữu hạn. Blocking I/O phải chạy ngoài async executor khi Engine tích hợp ở 02.02/03.
- Migration SQL đánh số liên tục, có up/down. Mỗi lần chuyển version chạy trong một transaction IMMEDIATE, gồm cả schema và journal. Journal giữ tên và nguyên văn up/down SQL để phát hiện drift, không dùng hash không bảo mật để nhận diện migration.
- Mở database chỉ nâng cấp. Database có lịch sử thiếu/sai, nội dung migration khác hoặc version mới hơn binary bị từ chối. Downgrade chỉ chạy qua API migration với version đích rõ ràng.
- Session pin `package_id`; foreign keys ngăn round dùng question của package khác và answer dùng event của session khác. `(platform, event_id)` unique toàn bộ tập event còn giữ local.
- Event log có sequence trong session; snapshot lưu sequence và chỗ cho SHA-256. Append-only writer, checksum verification và replay thuộc 02.03, không được coi là đã có chỉ nhờ schema.
- Mốc monotonic được lưu như số ms kèm `clock_epoch_id`, chỉ có nghĩa trong cùng một runtime clock; không serialize `Instant`. Engine phải xử lý clock epoch khác khi restart.
- Account/device chỉ chứa opaque ID và tham chiếu credential vault. Settings có cột cấu hình cụ thể; không dùng key/value tùy ý để lưu credentials. Schema ban đầu không lưu raw chat; payload event log/snapshot chỉ dành cho state/event nghiệp vụ đã lọc, repository ở 02.02/02.03 phải giữ boundary này.

## Alternatives

- PostgreSQL local: thêm dịch vụ cần cài và vận hành, không phù hợp ứng dụng desktop local-first.
- SQLite hệ thống: khác version và feature giữa máy; bundled giữ nhất quán CHECK JSON/STRICT và foreign key.
- Chỉ `PRAGMA user_version`: không phát hiện migration đã bị sửa hoặc lịch sử thiếu; dùng journal riêng.

## Consequences

- Rollback có thể xóa dữ liệu của bảng bị bỏ; chỉ dùng khi có yêu cầu rõ ràng và backup. Không tự downgrade khi mở file.
- WAL không thay thế transaction nghiệp vụ; result/leaderboard/event log phải được ghi cùng transaction ở 02.02.
- Không có raw token column không có nghĩa SQLite đã được mã hóa: secrets vẫn phải ở credential vault và payload phải được sanitize trước khi ghi.
- Migration đã phát hành không sửa; thay đổi schema phải thêm version mới. Fixture v1 được giữ cố định để kiểm nâng cấp.

## Status

Accepted (2026-11-15, work package 02.01).

## Tài liệu liên quan

- [ADR index](./README.md)
- [SQLite plan](../../crates/persistence-sqlite/PLAN.md)
- [Schema/migrations](../../crates/persistence-sqlite/plans/01-schema-migrations.md)
- [Game Engine recovery](../../crates/game-engine/plans/05-recovery.md)
