# 08.02b — Kiểm tra preflight khi bắt đầu phiên

- [x] Studio công bố readiness dựa trên checklist hiện tại.
- [x] Local API từ chối `start_session` mới khi Studio chưa sẵn sàng. Retry đã commit vẫn đọc receipt.
- [x] Kiểm với Engine và SQLite thật, gồm retry sau khi sẵn sàng và sau restart.

Studio sở hữu checklist và cập nhật một cờ readiness dùng chung giữa `/ready` và worker. Local API cho phép cấu hình kiểm tra này theo ứng dụng. Worker giữ quyền chạy command và kiểm cờ sau khi đọc cache và durable receipt. `start_session` mới gặp blocker nhận HTTP 503 và có thể dùng lại cùng `command_id`. Engine vẫn kiểm pack/version và pin nội dung trong giao dịch hiện có.

Các nguồn connector, entitlement/catalog và OBS thực tế được gắn ở các phần onboarding tiếp theo. Runtime Studio khởi động chưa sẵn sàng. Bộ kiểm tích hợp dùng checklist do test cung cấp và dữ liệu fixture.

Test tích hợp xác nhận thiếu riêng connector hoặc pack đều trả HTTP 503. Cùng command được chấp nhận khi checklist chỉ còn cảnh báo. Retry trả `duplicate` cả sau khi thêm blocker và sau restart. Shutdown vẫn ghi checkpoint và token control cũ vẫn hết hiệu lực.

`cargo test --workspace --locked --offline` đạt trên Windows GNU. Các bài thử cần Chromium hoặc OBS riêng giữ chế độ chạy theo yêu cầu.

## Tài liệu liên quan

- [08.02 — Onboarding và preflight](./02-onboarding.md)
- [08.02a — Checklist trước buổi live](./02a-preflight-checklist.md)
- [05.03 — Command API](../../../crates/local-api/plans/03-command-api.md)
- [ADR 0032 — Readiness cho lệnh bắt đầu phiên Studio](../../../docs/decisions/0032-studio-start-readiness.md)
