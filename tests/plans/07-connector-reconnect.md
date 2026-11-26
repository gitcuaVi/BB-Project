# 15.02d — Kết nối lại connector và chống tính điểm trùng

- [x] Dùng connector theo trait `PlatformConnector` để ngắt kết nối sau khi Engine nhận một lô mà cursor chưa commit.
- [x] Resume từ cursor đã commit, phát lại lô cũ và nhận tiếp comment mới qua Local API và SQLite thật.
- [x] Kiểm comment phát lại bị loại theo event ID, người chơi mới vẫn được nhận và kết quả vòng chỉ tính mỗi comment một lần.

Dùng lại connector theo kịch bản của bộ conformance. Chạy bằng `cargo test -p live-quiz-local-api --test events --locked`. Kịch bản dùng dữ liệu tổng hợp và loopback, chạy trong bộ test Rust CI.

Đã đạt trên Windows ngày 2026-11-26. Lô phát lại nhận `duplicate_event`. Kết quả đã lưu có ba comment đúng và mỗi người chơi được cộng đúng một lần.

## Tài liệu liên quan

- [Kiểm thử hệ thống](../PLAN.md)
- [Connector Core](../../crates/connector-core/PLAN.md)
- [Engine idempotency](../../crates/game-engine/plans/04-command-idempotency.md)
