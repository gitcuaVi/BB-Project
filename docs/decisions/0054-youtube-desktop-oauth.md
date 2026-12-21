# 0054 — OAuth YouTube cho ứng dụng desktop

## Bối cảnh

Đọc live chat YouTube cần access token của chính kênh đang live. Studio là ứng dụng cài trên Windows, không có backend giữ token thay người dùng, và buổi live dài hơn thời hạn khoảng một giờ của access token.

## Quyết định

Dùng luồng "installed app" của Google: trình duyệt hệ thống mở trang đồng ý, Google redirect về `http://127.0.0.1:<port>/` do Studio lắng nghe, Studio đổi code lấy token với PKCE S256 và `state` ngẫu nhiên 128 bit. Scope duy nhất là `youtube.readonly`; yêu cầu `access_type=offline` và `prompt=consent` để luôn có refresh token.

`connector-youtube` sở hữu giao thức (tạo URL, kiểm redirect, đổi code, refresh, thu hồi) vì đây là chi tiết của nền tảng. Crate dùng Reqwest, `sha2`, `base64` và `getrandom`, đều đã có trong workspace. Client HTTP giống client Cloud của Studio: chỉ HTTPS, không proxy hệ thống, không theo redirect, không tự thử lại, có timeout và giới hạn body 16 KiB.

Mọi kiểu bí mật (code, verifier, state, access token, refresh token, client secret) che giá trị trong `Debug`, không có `Serialize` và lỗi chỉ là mã cố định. Studio (09.01b) mở trình duyệt, chạy loopback listener và lưu refresh token trong Windows Credential Manager qua trait kho phía native của ADR 0053; token không đi vào WebView, SQLite hay log.

## Phương án đã cân nhắc

Luồng OOB (dán mã thủ công) đã bị Google ngừng hỗ trợ. Device code flow của Google không cho phép scope YouTube. WebView nhúng trong Studio bị Google chặn đăng nhập và cho app đọc được mật khẩu. Đặt OAuth trong runtime Studio sẽ đưa chi tiết của nền tảng ra ngoài connector.

## Hệ quả

Client ID/secret desktop được phân phối cùng app; Google không coi secret này là bí mật với app cài đặt, nên an toàn dựa trên PKCE và `state`. Khi OAuth consent screen còn ở trạng thái Testing, Google hết hạn refresh token sau 7 ngày và chỉ người dùng thử được thêm mới đăng nhập được; `youtube.readonly` là scope nhạy cảm nên phát hành rộng cần Google xác minh app. `invalid_grant` khi refresh nghĩa là người dùng phải kết nối lại; Studio hiển thị trạng thái này thay vì thử lại.

## Trạng thái

Chấp nhận cho 09.01a. 09.01b triển khai phần Studio theo đúng quyết định này, xem [09.01b](../../crates/connector-youtube/plans/01b-studio-oauth-flow.md).

## Tài liệu liên quan

- [09.01a — OAuth client](../../crates/connector-youtube/plans/01a-oauth-client.md)
- [ADR 0053 — Secret chỉ ghi một chiều](./0053-studio-write-only-secrets.md)
- [OAuth 2.0 for iOS & Desktop Apps](https://developers.google.com/identity/protocols/oauth2/native-app)
- [RFC 7636 — PKCE](https://www.rfc-editor.org/rfc/rfc7636)
