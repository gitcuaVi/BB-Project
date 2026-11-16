# 0011 — Snapshot và replay của settled session

## Context

02.02 ghi event receipt với đầy đủ result/leaderboard. 02.03 cần khôi phục deterministic từ journal hoặc snapshot khi restart; state machine runtime chưa triển khai.

## Decision

- Core sở hữu `SettledSession`, sequence, snapshot metadata và port recovery. Reducer chỉ dựng projection kết quả đã chốt, không quyết định state/timer, không tính lại điểm. Event hiện hỗ trợ duy nhất `round_result_committed` version 1; transition events sẽ được thêm khi Engine có type ở 03.05.
- Append writer dùng chung chỉ INSERT receipt typed trong transaction result/leaderboard. Không public API ghi JSON tùy ý, update/delete event hoặc append settlement ngoài transaction nghiệp vụ.
- Checkpoint do adapter tạo từ state đã replay trong transaction IMMEDIATE. Snapshot version tăng trong session; ghi lặp cùng head/clock epoch là no-op. Không pruning trong 02.03.
- Snapshot JSON là envelope version 1 chứa snapshot version, session, event cursor, clock epoch và settled state. SHA-256 tính trên UTF-8 của toàn bộ envelope; metadata cột SQL phải khớp envelope. Không serialize instant hoặc tự quy đổi deadline giữa epoch.
- Dùng `sha2` 0.10 ở adapter: hash chuẩn, thuần Rust, không phụ thuộc crypto nền tảng và không đưa hashing/I/O vào Domain. Version quản lý tại workspace, khóa trong Cargo.lock.
- Payload event/snapshot tối đa 16 MiB. Reader kiểm kích thước bằng SQL trước khi materialize JSON; snapshot quá cỡ được reject/fallback, event quá cỡ là lỗi và writer rollback.
- Recovery dùng một read transaction để có cùng view snapshot/journal/result. Chọn snapshot hợp lệ mới nhất; checksum/payload/metadata/version/cursor lỗi sẽ có rejection diagnostic và thử bản cũ, cuối cùng replay từ đầu. Unknown journal event/version, gap hoặc sai invariant trả lỗi; không skip event.
- Kiểm continuity của journal và đối chiếu tập result bền vững để phát hiện mất event, kể cả tail bị xóa. Adapter không sửa projection trong thao tác đọc/replay.
- SHA-256 phát hiện hỏng dữ liệu, không chứng minh tính xác thực chống người có quyền sửa toàn bộ file. Snapshot chứa metadata người chơi như receipt, không raw platform payload/comment/token.

## Alternatives

- Hash không mật mã: không dùng cho integrity checksum đã quy định SHA-256.
- Chỉ snapshot JSON không bao phủ metadata: cursor bị đổi có thể gây skip event.
- Bỏ qua event lạ hoặc snapshot hỏng âm thầm: có thể khôi phục thiếu điểm và che lỗi vận hành.
- Khôi phục luôn state/timer live: vượt scope trước khi Engine định nghĩa transition/recovery policy.

## Consequences

- Snapshot và receipt hiện lưu leaderboard đầy đủ, cần retention và load testing trước production.
- Consumer phải kiểm rejection diagnostic và xử lý lỗi recovery; không tự resume phiên đang live.
- Format nội bộ version 1, không thay public JSON contracts hoặc schema SQL hiện tại.

## Status

Accepted (2026-11-16, work package 02.03).

## Tài liệu liên quan

- [02.03](../../crates/persistence-sqlite/plans/03-snapshot-event-log.md)
- [ADR 0010](./0010-atomic-round-settlement.md)
- [ADR 0005](./0005-sqlite-event-log-snapshot.md)
- [Game Engine recovery](../../crates/game-engine/plans/05-recovery.md)
