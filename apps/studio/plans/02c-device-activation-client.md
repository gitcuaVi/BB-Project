# 08.02c — Client kích hoạt thiết bị

- [x] Đổi mã kích hoạt một lần lấy thông tin thiết bị theo Cloud API v1.
- [x] Xác minh request/response ở Rust và xử lý lỗi bằng mã ổn định.
- [x] Giữ thông tin xác thực trong Rust, kiểm bằng fixture hợp đồng và HTTP loopback.

Streamer đăng nhập trên web để lấy mã kích hoạt. Client Studio dùng HTTPS tới origin Cloud được cấu hình từ phía native. POST kích hoạt có timeout, giới hạn response, từ chối redirect và retry tự động vì mã chỉ dùng một lần. Lỗi không đưa body, token hoặc mã kích hoạt vào nhật ký. Giao diện nhập mã và lưu cặp token trong Windows Credential Manager thuộc phần nối client với host.

Runtime dùng Reqwest và Serde sẵn trong workspace. `UtcTimestamp` từ Connector Core chỉ kiểm định dạng UTC dùng chung của hợp đồng. Sáu bài kiểm trên Windows GNU xác minh request theo fixture, cả thư mục fixture hợp lệ và không hợp lệ của token, HTTPS origin, HTTP loopback, redirect, giới hạn phản hồi và rate limit.

## Tài liệu liên quan

- [08.02 — Onboarding và preflight](./02-onboarding.md)
- [Cloud Identity và devices](../../../services/core-api/plans/01-identity-devices.md)
- [Cloud Core OpenAPI v1](../../../contracts/openapi/cloud-core.v1.openapi.json)
