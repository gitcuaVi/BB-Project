# 02.03 — Snapshot và event log

## Phạm vi

Phục hồi các vòng đã chốt bằng event receipt typed của 02.02: append-only writer dùng chung trong transaction settlement, checkpoint có SHA-256, chọn snapshot hợp lệ gần nhất và replay tail theo sequence. Chỉ khôi phục kết quả/leaderboard; không chuyển state phiên/vòng hoặc chạy lại timer. Engine runtime recovery và các event transition chưa tồn tại thuộc 03.05.

## Công việc

- [x] Type/port recovery phía core, deserialize có validation và reducer thuần cho settled session.
- [x] Tách append-only writer; giữ nguyên JSON receipt version 1 và atomic settlement.
- [x] Snapshot append-only, checksum bao phủ payload và metadata; checkpoint lặp lại an toàn.
- [x] Đọc nhất quán trong transaction; fallback snapshot cũ hoặc toàn bộ journal với diagnostic có kiểu.
- [x] Từ chối sequence gap, unknown event/version, session/round sai và journal thiếu so với result projection.
- [x] Kiểm replay từ đầu/snapshot/tail, restart, corruption/fallback, rollback snapshot và writer đồng thời.
- [x] Cập nhật plan, README, ADR và CI hiện có.

## Nghiệm thu

- Cùng journal cho cùng result, leaderboard và tie-break trước/sau restart.
- Snapshot hỏng không bị dùng; fallback có diagnostic, event lỗi không được bỏ qua.
- Result retry 02.02 và crash recovery vẫn đạt; không sửa migration đã phát hành.
- Không nhận JSON/raw comment/token tùy ý. Dependency hash chỉ ở adapter.
- fmt, Clippy `-D warnings` và toàn bộ Rust workspace tests đạt.

## Kết quả

- `recovery::SettledSession` và `SessionRecoveryRepository` ở domain; adapter implement `recover_session` và `checkpoint_session`. Deserialize receipt/snapshot validate lại leaderboard và applied round IDs, giữ nguyên serialized receipt v1.
- Shared writer chỉ INSERT trong transaction settlement, kiểm continuity và coverage result/receipt trước cấp sequence; không có public API ghi raw JSON hoặc update/delete log.
- Snapshot envelope version 1 bao gồm version/session/cursor/clock epoch; SHA-256 bao phủ UTF-8 JSON, kiểm khớp metadata SQL. Checkpoint tạo từ durable state, lặp head/epoch trả `AlreadyStored`; đổi epoch tạo bản mới và giữ metadata cũ.
- Recovery transaction nhất quán; chọn snapshot hợp lệ mới nhất rồi replay ordered tail. Snapshot hỏng trả rejection reason và thử bản cũ/full journal; unknown event/version và journal/result không khớp là lỗi. Không tự sửa SQL projection hoặc resume runtime.
- Giới hạn mỗi payload event/snapshot 16 MiB; SQL không materialize payload quá giới hạn khi đọc recovery. Snapshot quá cỡ bị reject/fallback; event quá cỡ là lỗi. Result projection vẫn chứa result nhỏ với giới hạn domain.
- 17 test adapter mới (gồm subprocess harness), 6 test domain mới; tổng SQLite 41 test, Rust workspace 199 test đạt. Property replay 250 seed, 1–12 vòng, checkpoint ở đầu/giữa/cuối; giữ nguyên result, previous rank, join order và tie-break.
- Test snapshot checksum/metadata/schema/payload lỗi, snapshot vượt journal, tất cả snapshot hỏng, unknown event trước snapshot, gap/missing tail, session sai, result mismatch và payload quá cỡ. Recovery không tạo checkpoint khi journal lỗi.
- Reopen từ snapshot + tail giữ nguyên state, retry settlement cũ không thay đổi state. SQL failure và subprocess exit trước checkpoint commit giữ snapshot cũ; checkpoint concurrent với settlement cho một head nhất quán. Toàn bộ crash tests 02.02 vẫn đạt.
- Dependency mới `sha2` 0.10.9 (workspace/lock) chỉ ở adapter; không sửa schema SQL/contract public hoặc thêm I/O/hash dependency vào domain. CI Rust hiện có tự chạy tất cả test mới qua workspace; fmt/Clippy `-D warnings` sạch.

## Tài liệu liên quan

- [Module plan](../PLAN.md)
- [02.02](./02-repository-adapters.md)
- [ADR 0010](../../../docs/decisions/0010-atomic-round-settlement.md)
- [ADR 0011](../../../docs/decisions/0011-settled-session-recovery.md)
- [Game Engine recovery 03.05](../../game-engine/plans/05-recovery.md)
- [Module dependencies](../../../docs/architecture/MODULE_DEPENDENCIES.md)
