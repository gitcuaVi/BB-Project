# 09.01b — Studio kết nối và ngắt kết nối kênh YouTube

- [x] Studio mở trình duyệt mặc định tới trang đồng ý của Google và chạy loopback listener có thời hạn (5 phút) để nhận redirect.
- [x] Lưu refresh token trong Windows Credential Manager, tách hồ sơ Live và Simulator.
- [x] Nút Kết nối, Hủy chờ đăng nhập và Ngắt kết nối; trạng thái hiển thị trong cửa sổ Studio.
- [x] Ngắt kết nối thu hồi quyền ở Google khi gọi được và luôn xóa token trên máy.
- [x] Client ID đọc từ biến môi trường `LQS_YOUTUBE_CLIENT_ID` (và `LQS_YOUTUBE_CLIENT_SECRET` nếu có) hoặc giá trị gắn lúc build. Chưa cấu hình thì nút Kết nối tắt và giải thích lý do.

## Thiết kế

Luồng nằm ở `apps/studio/runtime/src/youtube_connection`; host Tauri chỉ cấp phần Windows (trình duyệt, Credential Manager, client ID).

- `YoutubeConnection` nhận `SecretStore`, `BrowserLauncher` và `OAuthGateway` qua trait nên test không gọi Google thật. `OAuthClient` của 09.01a là bản thật.
- `ConnectionGate` dùng chung cho mọi lệnh: một lúc chỉ có một thao tác kết nối hoặc ngắt kết nối; bấm lần hai nhận `youtube_connect_busy`. Hủy dùng bộ đếm `watch`, nên không mất tín hiệu và bấm Hủy lúc rảnh không làm hỏng lần đăng nhập sau.
- Listener chỉ bind `127.0.0.1` với cổng tạm. Request không phải `GET`, không đúng `state` hoặc không đúng đường dẫn nhận 400/405 và bị bỏ qua, nên favicon hay request lạ không làm hỏng đăng nhập. Người dùng từ chối thì kết thúc ngay. Trang phản hồi là tĩnh, không phản chiếu input; CSP chỉ cho khối style của chính trang (hash SHA-256) và không cho tải gì ([08.07](../../../apps/studio/plans/06-control-room.md)).
- Mỗi kết nối được đọc trên một task riêng (tối đa 8, hạn 2 giây mỗi kết nối), nên socket rảnh do trình duyệt preconnect hoặc tiến trình khác không làm trễ redirect thật, hạn chót hay nút Hủy.
- Runtime chỉ cho trình duyệt mở URL `https://accounts.google.com/...` không kèm user/password. Trình duyệt được mở bằng `%SystemRoot%\System32\rundll32.exe url.dll,FileProtocolHandler` với URL là một đối số, không qua shell; mã thoát khác 0 báo `youtube_browser_unavailable`.
- Nút Hủy dừng được cả bước đổi code.
- Biến môi trường `LQS_YOUTUBE_CLIENT_ID` và `LQS_YOUTUBE_CLIENT_SECRET` chỉ có tác dụng ở bản debug; bản release dùng giá trị gắn lúc build.
- Entry trong vault không đọc được (hỏng hoặc không phải của Studio) vẫn bị xóa khi Ngắt kết nối và báo `NotConfirmed`, nên Ngắt kết nối không bao giờ kẹt.
- Đăng nhập thất bại không xóa token đang có. Chỉ khi đổi code thành công mới ghi đè.
- `SecretKind::YoutubeRefreshToken` không nhập được từ giao diện: `SecretService::save` và `revoke` từ chối kind này, và không có lệnh nào trả token về WebView. `SecretStore::read` chỉ dành cho code native.
- Lệnh trả về mã lỗi cố định (`youtube_connect_timed_out`, `youtube_oauth_denied`, ...). Log Studio chỉ ghi mã đó.

## Ngắt kết nối

`Revocation::Revoked` khi Google xác nhận; `NotConfirmed` khi không gọi được Google (token vẫn bị xóa khỏi máy và giao diện hướng dẫn gỡ quyền trong tài khoản Google); `NotConnected` khi không có token.

## Kiểm thử

- Runtime: 13 test cho luồng (bỏ qua request lạ, POST với state đúng bị từ chối, từ chối đồng ý, hết thời gian, hủy, bấm đôi, đổi code lỗi giữ token cũ, vault lỗi, chưa cấu hình, hồ sơ Simulator, URL không phải Google, ngắt kết nối ba trường hợp), 2 test cho trang phản hồi và 2 test cho loại secret mới.
- Giao diện: 7 test Node cho trạng thái, chờ đăng nhập, hủy, lỗi an toàn, xác nhận ngắt kết nối và làm mới khi lấy lại focus.

## Giới hạn đã biết

- Kết nối lại ghi đè refresh token cũ mà không thu hồi nó. Cố ý: Google thu hồi cả grant khi thu hồi một refresh token của cùng client, nên thu hồi token cũ có thể làm mất token mới. Quyền cũ vẫn gỡ được trong tài khoản Google.
- Redirect có `state` đúng nhưng `error` khác `access_denied` bị bỏ qua và Studio chờ tới hết hạn; người dùng có thể bấm Hủy. Phân biệt trường hợp này cần thêm mã lỗi vào giao thức 09.01a.
- URL đồng ý (gồm `state` và code challenge, không gồm verifier) hiện trên dòng lệnh của `rundll32`, nên tiến trình khác của cùng người dùng đọc được. Không khai thác được vì verifier không rời tiến trình Studio.

## Rà soát bảo mật

Đã rà soát bằng security-reviewer: không có lỗi CRITICAL. Đã sửa Ngắt kết nối bị kẹt với entry hỏng, listener xử lý tuần tự, Hủy không dừng được bước đổi code, đường dẫn `rundll32`, bỏ qua mã thoát và override client ID ở bản release.

## Chưa làm

- Chưa thử với Google thật: cần OAuth client Desktop app và tài khoản test (xem ràng buộc ở [09.01a](./01a-oauth-client.md)).
- Preflight vẫn coi nền tảng live là chưa kết nối. Có token chưa nghĩa là đang nhận chat; việc nối vào preflight thuộc 09.02–09.03.
- Dùng token (refresh trước khi hết hạn, gọi YouTube API) thuộc 09.02.

## Tài liệu liên quan

- [YouTube Connector plan](../PLAN.md)
- [09.01a — OAuth client](./01a-oauth-client.md)
- [ADR 0054 — OAuth YouTube cho desktop](../../../docs/decisions/0054-youtube-desktop-oauth.md)
- [ADR 0053 — Secret chỉ ghi một chiều](../../../docs/decisions/0053-studio-write-only-secrets.md)
- [Studio settings và secrets](../../../apps/studio/plans/04-settings-secrets.md)
