# 09.01a — OAuth client cho desktop

- [x] Tạo URL đồng ý của Google với loopback redirect, PKCE S256, `state` ngẫu nhiên, scope `youtube.readonly`, `access_type=offline`, `prompt=consent`.
- [x] Kiểm redirect: đúng `state`, đúng đường dẫn `/`, một `code` duy nhất, phân biệt người dùng từ chối với redirect lạ.
- [x] Đổi code, refresh và thu hồi token qua token/revoke endpoint của Google.
- [x] Kiểu bí mật che giá trị trong `Debug`; lỗi là mã cố định không mang URL, body hay token.
- [x] Kiểm bằng server giả lập trên loopback; không gọi Google thật.

Module `oauth` trong `connector-youtube` chỉ làm giao thức. `begin_authorization` trả URL cho trình duyệt và một `PendingAuthorization` dùng một lần; `accept_callback` nhận request-target mà loopback server nhận được và trả `AuthorizationCode`. `OAuthClient::exchange` tiêu thụ `PendingAuthorization` nên verifier không thể dùng lại.

Phân loại lỗi để Studio biết phải làm gì: `invalid_grant` và thiếu scope YouTube cần kết nối lại (`requires_reconnect`); 5xx, 429, mất mạng và timeout có thể thử lại (`is_retryable`); `invalid_client` là lỗi cấu hình client ID. Thu hồi token đã vô hiệu (`invalid_token`) tính là thành công để ngắt kết nối luôn hoàn tất. Đổi code mà không có refresh token bị coi là phản hồi lỗi, vì buổi live sẽ dừng khi access token hết hạn.

Phản hồi phải là `application/json`, tối đa 16 KiB, `token_type` là Bearer, `expires_in` trong 60–86400 giây và token chỉ gồm ký tự của RFC 6750. Người dùng có thể bỏ chọn quyền YouTube ở màn hình đồng ý chi tiết; khi đó `scope` thiếu `youtube.readonly` và Studio nhận `ScopeNotGranted`.

Bài kiểm xác nhận challenge theo ví dụ RFC 7636, tham số URL, URL không chứa client secret hay verifier, `state`/verifier mới cho mỗi lần đăng nhập, 12 dạng redirect sai, form gửi đi khi đổi code và refresh, xoay vòng refresh token, ánh xạ lỗi, từ chối phản hồi quá lớn hoặc sai content type, thu hồi lặp lại và lỗi kết nối không lộ địa chỉ.

## Ràng buộc khi chạy thật

- Cần OAuth client loại Desktop app trên Google Cloud và bật YouTube Data API v3.
- Consent screen ở trạng thái Testing: chỉ tài khoản test được thêm mới đăng nhập được và refresh token hết hạn sau 7 ngày.
- `youtube.readonly` là scope nhạy cảm; phát hành cho người ngoài cần Google xác minh app.

## Chưa làm

09.01b: Studio mở trình duyệt, chạy loopback listener có thời hạn, lưu refresh token trong Credential Manager, nút kết nối/ngắt kết nối và đọc client ID từ cấu hình.

## Tài liệu liên quan

- [YouTube Connector plan](../PLAN.md)
- [ADR 0054 — OAuth YouTube cho desktop](../../../docs/decisions/0054-youtube-desktop-oauth.md)
- [09.04a — Fixture và conformance](./04a-fixture-conformance.md)
