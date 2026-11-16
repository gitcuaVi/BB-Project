# 02.04 — Retention và privacy

## Phạm vi

Policy raw-comment window (mặc định 0, hiện không có raw-comment storage), retention lịch sử phiên đã kết thúc theo batch, export lịch sử local có allowlist và xóa dữ liệu local. Không thêm raw chat/token storage, không pruning từng receipt/snapshot của phiên còn giữ và không điều khiển state Engine.

## Công việc

- [x] Migration mới thêm terminal-session retention window và partial index; giữ migration/fixture đã phát hành.
- [x] Policy có validation, lưu idempotent; cutoff UTC inject và batch có giới hạn.
- [x] Batch xóa nguyên phiên completed/aborted hết hạn; không xóa active/paused hoặc ended_at không parse được.
- [x] Export JSON versioned từ consistent read transaction, chọn field rõ ràng và publish file nguyên tử không ghi đè.
- [x] Xóa một phiên hoặc reset local database nguyên tử, idempotent, từ chối phiên còn sử dụng.
- [x] Kiểm migration up/down/failure, cutoff boundary, restart/replay, rollback/crash, concurrent job, export failure và privacy canary.
- [x] Cập nhật plan, README, ADR và commit sau khi Rust checks đạt.

## Nghiệm thu

- Không làm hỏng replay của phiên còn giữ; batch lặp không xóa trùng hoặc đụng phiên đang live.
- Export không chứa credential/vault reference, raw platform payload hoặc manifest/question JSON tùy ý.
- Export lỗi không để lại file đích dở dang hoặc ghi đè file có sẵn.
- Delete/reset rollback toàn bộ nếu một statement lỗi; schema/migration journal vẫn giữ sau reset.
- Không thêm dependency ngoài lock; fmt/Clippy/workspace tests đạt trong CI Rust hiện có.

## Kết quả

- Migration 3 thêm `completed_session_retention_hours` mặc định 720 giờ và partial index; up/down giữ dữ liệu v2/settings cũ. Collision index sau ADD COLUMN rollback cả column/journal. Fixture v1 và migration 1/2 không đổi; mở fixture v1 nâng thẳng tới v3 và giữ pinned session.
- Policy raw 0–8760 giờ (default 0, không raw storage), terminal history 0–87600 giờ (default 720). Constructor/deserialize validate, setter idempotent và giữ qua reopen. UTC time/batch có value object riêng, batch size 1–100.
- Batch IMMEDIATE dùng `unixepoch(ended_at,'subsec')` giữ boundary millisecond; 0 giờ hết hạn ngay. Xóa trọn phiên completed/aborted, giữ active/paused, future/missing/không parse được ended_at. FK cascade xóa mọi session child, giữ cache và recovery của survivor.
- Manual delete/reset có guard/idempotency. Reset xóa history/cache/account/device/checkpoint và trả settings về defaults, giữ schema/journal, reopen và dùng lại được. `secure_delete=ON` được kiểm khi mở/reopen; không cam kết forensic erasure/WAL/backups hoặc xóa OS vault.
- Export history JSON v1 có fixture cố định `tests/fixtures/history-export.v1.json`; không thay public contract/generated SDK. Allowlist gồm policy, session metadata/pinned version và settled results/leaderboard, không SQL dump/vault refs/arbitrary cache JSON. Dữ liệu corruption làm export thất bại, snapshot fallback có count trong report.
- Export stream từ một read transaction, temp file cùng thư mục, flush/sync và persist no-clobber. Existing destination giữ nguyên; lỗi I/O/recovery không tạo file đích dở dang và temp được cleanup. Test connection khác reset giữa export vẫn cho lịch sử từ read view ban đầu.
- 19 test mới (gồm subprocess harness và 2 test export nội bộ); tổng SQLite 60 test, Rust workspace 218 test đạt. Kiểm rollback batch/reset, process exit trước commit của batch/session-delete/reset, retry/reopen, concurrent batches không xóa trùng và toàn bộ recovery 02.03 còn đạt.
- fmt và Clippy workspace/all-targets/all-features `-D warnings` sạch. CI Rust hiện có tự chạy tests/migrations/fixture qua workspace. Build local cuối dùng thư mục target riêng để không chia sẻ artifact với bản 02.02 đã export khi tách commit.
- `tempfile` chuyển từ dev sang runtime để atomic export, thêm dependency trực tiếp `serde` đã có trong workspace/lock để derive validated DTO; không thêm external crate/version mới, không thêm I/O vào Domain. Quyết định ở ADR 0012.

## Tài liệu liên quan

- [Module plan](../PLAN.md)
- [Recovery 02.03](./03-snapshot-event-log.md)
- [ADR 0012](../../../docs/decisions/0012-local-retention-privacy.md)
- [Functional flows](../../../docs/architecture/FUNCTIONAL_FLOWS.md)
