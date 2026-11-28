# 08.02l — Client xoay vòng token thiết bị

- [x] Gọi endpoint refresh theo Cloud API v1 và xác minh cặp token mới thuộc đúng thiết bị.
- [x] Phân biệt lỗi Cloud xác nhận với kết quả chưa xác định sau khi gửi request.
- [x] Kiểm fixture và HTTP loopback cho xoay vòng, thiết bị sai, token bị từ chối và mất phản hồi.

Work package này cung cấp client native. Việc điều phối một lượt refresh, ghi cặp token mới vào Credential Manager và dùng lại request Cloud sau refresh thuộc phần tích hợp host.

Client gửi POST một lần qua HTTPS origin của thiết bị. Cloud xoay vòng refresh token khi xử lý thành công. Sau mất phản hồi, client trả trạng thái chưa xác định để host ngăn gửi lại token cũ. Client phân biệt token bị từ chối, thiết bị bị thu hồi và giới hạn tần suất bằng mã lỗi hợp đồng. Thông tin xác thực chỉ đi qua Rust.

## Tài liệu liên quan

- [08.02 — Onboarding và preflight](./02-onboarding.md)
- [08.02c — Client kích hoạt thiết bị](./02c-device-activation-client.md)
- [Cloud Core OpenAPI v1](../../../contracts/openapi/cloud-core.v1.openapi.json)
- [ADR 0040 — Xử lý kết quả refresh chưa xác định](../../../docs/decisions/0040-studio-device-token-refresh.md)
