# 0012 — Local retention, export và deletion

## Context

02.03 cần journal liên tục để replay. Xóa riêng event/snapshot có thể phá recovery và vẫn để lại dữ liệu người chơi ở các projection khác. Schema không lưu raw chat; secrets nằm trong OS vault.

## Decision

- Giữ raw-comment retention window 0–8760 giờ, mặc định 0. Giá trị khác 0 là cấu hình dành cho consumer sau này, không bật lưu raw chat; 02.04 không thêm raw-comment table/API.
- Migration 3 thêm `completed_session_retention_hours` 0–87600, mặc định 720 giờ (30 ngày), và partial index cho terminal sessions có ended_at. Không sửa migration cũ.
- Maintenance batch nhận UTC Unix seconds từ caller và batch size 1–100. Xóa session completed/aborted có ended_at UTC parse được và không muộn hơn cutoff; 0 giờ nghĩa hết hạn ngay khi đã kết thúc. Active/paused luôn giữ, kể cả ended_at cũ. Timestamp tương lai hoặc không parse được không tự xóa.
- Batch chạy transaction IMMEDIATE, xóa nguyên session và toàn bộ children qua foreign keys; không pruning log/snapshot riêng lẻ. Caller chạy các batch trên persistence worker, có thể dừng giữa các batch; không thêm background thread/scheduler trước Engine.
- Manual delete session và reset database cũng IMMEDIATE, idempotent. Chặn active/paused; không tự chuyển state để xóa. Reset xóa session history, content cache, account/device metadata/checkpoint và trả settings về defaults; giữ schema/migration journal. Không tự xóa credentials ở OS vault.
- Bật SQLite `secure_delete=ON` cho connection. Đây là logical deletion có overwrite free cells; WAL/readers, filesystem backups và media vẫn có vòng đời riêng, không cam kết forensic erasure.
- Export JSON nội bộ version 1 gồm policy, session metadata/version nội dung đã pin và settled results/leaderboard đã validate qua recovery. Chọn field theo allowlist; không dump SQL, credential/vault references, manifest/question JSON tùy ý hoặc raw chat. Đây là history export, không phải full database backup/import format.
- Export dùng một read transaction, stream từng session; tạo temporary file cùng thư mục, flush/sync rồi persist no-clobber. Lỗi không publish partial output; file đích có sẵn không bị ghi đè. Recovery lỗi phải làm export thất bại, không lặng lẽ bỏ session.
- Đưa `tempfile` đang có trong lock từ dev sang runtime để dùng atomic no-clobber publication và cleanup; không thêm external dependency mới. Privacy maintenance thuộc adapter, không thêm SQL/time/filesystem vào Domain.
- Thêm dependency trực tiếp `serde` đã có trong workspace/lock để derive allowlist export DTO và deserialize policy có validation; không serialize SQL row/map tùy ý.

## Alternatives

- Xóa raw-event rows theo thời gian bất kể session: phá continuity/dedup và còn PII trong snapshot/result.
- Dump file SQLite: export cả credential references và arbitrary cache payload, không đáp ứng allowlist.
- Ghi trực tiếp file đích: lỗi giữa export để lại partial JSON hoặc ghi đè dữ liệu có sẵn.

## Consequences

- Hết retention window sẽ mất cả báo cáo và dedup metadata của phiên đã xóa. Cloud summaries có lifecycle riêng.
- Một batch giới hạn số session, không giới hạn byte/cascade rows của một phiên. Export giữ read view tới cuối, cần load testing trước production.
- Consumer Studio phải giải thích export/deletion và dừng/hoàn tất session qua Engine trước manual reset; không tích hợp UI trong 02.04.

## Status

Accepted (2026-11-16, work package 02.04).

## Tài liệu liên quan

- [02.04](../../crates/persistence-sqlite/plans/04-retention-privacy.md)
- [ADR 0005](./0005-sqlite-event-log-snapshot.md)
- [ADR 0011](./0011-settled-session-recovery.md)
- [Module dependencies](../architecture/MODULE_DEPENDENCIES.md)
