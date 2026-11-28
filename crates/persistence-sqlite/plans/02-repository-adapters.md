# 02.02 — Repository adapters

## Phạm vi

Port thuần Rust cho lưu/đọc kết quả vòng. Adapter nhận kết quả và leaderboard đã được Domain/Engine tính, ghi result + toàn bộ projection leaderboard + event receipt trong cùng transaction. Không tự chấm điểm, chuyển state hoặc nhận JSON/raw platform payload tùy ý.

Repository content/session/answer/voice sẽ được bổ sung khi consumer tương ứng có command/type; không tạo CRUD tổng quát trước nhu cầu. Snapshot/checksum, generic event writer/replay thuộc 02.03; retention thuộc 02.04.

Studio 08.02f bổ sung thao tác cache gói đã xác minh. Manifest, câu hỏi và tài nguyên ghi trong một transaction IMMEDIATE, với bảng tài nguyên ở migration 7. [08.02f](../../../apps/studio/plans/02f-verified-package-cache.md)

Studio 08.02i lưu change catalog và cursor cùng transaction bằng migration 8. Dấu thu hồi chặn cả gói đã cache và thao tác cài đặt đến muộn. [08.02i](../../../apps/studio/plans/02i-catalog-checkpoint.md)

Studio 08.02j đọc metadata theo trang và lưu package đã chọn bằng migration 9. Adapter xác minh package qua repository Engine trước khi ghi lựa chọn. [08.02j](../../../apps/studio/plans/02j-local-pack-picker.md)

## Công việc

- [x] Định nghĩa `RoundResultRepository` và `RoundSettlement` phía domain, không phụ thuộc SQLite.
- [x] Implement đọc result và commit nguyên tử bằng transaction IMMEDIATE.
- [x] Retry cùng round và cùng nội dung là no-op; nội dung khác trả conflict, kể cả sau restart.
- [x] Không cộng lại điểm, không cho retry cũ ghi đè leaderboard mới hơn.
- [x] Test rollback sau result, sau leaderboard và khi event append lỗi; reopen và concurrent writer.
- [x] Cập nhật module plan, README và ADR.

## Nghiệm thu

- Không có half-result/half-leaderboard/receipt khi bất kỳ statement nào lỗi.
- Event sequence được cấp trong transaction; concurrent writer không dùng trùng sequence.
- Payload chỉ gồm type nghiệp vụ, không có trường token, Authorization hoặc raw comment.
- fmt, Clippy và workspace tests đạt; CI Rust hiện có chạy các test mới.

## Kết quả

- 10 test mới (bao gồm subprocess harness), tổng SQLite 24 test; workspace 176 test đạt. `cargo fmt --all --check` và Clippy workspace/all-targets/all-features `-D warnings` sạch.
- Fault injection SQL trước delete/insert leaderboard và append receipt đều rollback; retry sau bỏ fault thành công. Subprocess thoát không chạy destructor tại ba điểm sau result, sau leaderboard và sau event, reopen vẫn giữ nguyên vòng trước và cho phép ghi lại vòng bị ngắt.
- Hai connection ghi cùng round chỉ có một `Committed` và một `AlreadyCommitted`, một receipt. Retry vòng trước sau reopen không ghi đè điểm vòng sau.
- Kiểm result theo session, thiếu round, collision event ID, receipt/result hỏng, snapshot thiếu round cũ và cùng user ID trên hai platform. Leaderboard lưu đầy đủ hơn 50 người, kể cả vòng không có người đúng.
- Không đổi schema/contract public. Dependency adapter mới là core domain; `serde_json` chuyển sang runtime để encode/decode type nghiệp vụ, không thêm external crate mới. Xem [ADR 0010](../../../docs/decisions/0010-atomic-round-settlement.md).
- Kiểm local dùng Rust 1.100 GNU, w64devkit 2.11.0 đã đối chiếu SHA-256 và linker Rust LLD. Toolchain/cache nằm trong `target/tooling`, không sửa PATH/cấu hình máy; thư mục được Git ignore.

## Tài liệu liên quan

- [Module plan](../PLAN.md)
- [Domain plan](../../domain/PLAN.md)
- [ADR 0005](../../../docs/decisions/0005-sqlite-event-log-snapshot.md)
- [Dependency direction](../../../docs/architecture/MODULE_DEPENDENCIES.md)
