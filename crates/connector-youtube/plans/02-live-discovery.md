# 09.02 — Live discovery

- [x] Liệt kê các buổi live đang phát của kênh đã đăng nhập (`liveBroadcasts.list`, `broadcastStatus=active`).
- [x] Lấy `liveChatId` của buổi được chọn.
- [x] Kiểm buổi live đang phát công khai và có live chat trước khi cho chọn.
- [x] Chọn buổi live trong cửa sổ Studio; lựa chọn giữ trong bộ nhớ của lượt chạy.

## Thiết kế

Connector (`crates/connector-youtube/src/discovery`):

- `LiveDiscoveryClient::list_active(&AccessToken)` gọi `GET /youtube/v3/liveBroadcasts` với `part=id,snippet,status`, `broadcastStatus=active`, `maxResults=50` và `fields` chỉ gồm trường cần dùng. Token đi trong header `Authorization`, không đi trong URL. Chỉ HTTPS, không proxy, không theo redirect, có timeout và giới hạn 256 KiB.
- `Broadcast::live_chat()` là cổng duy nhất tạo `LiveChat`: buổi phải ở `lifeCycleStatus=live` và có `liveChatId`. Buổi đang `testing` hoặc `liveStarting` bị từ chối vì người xem chưa bình luận được.
- Mục thiếu ID, ID có ký tự lạ hoặc thiếu snippet bị bỏ qua thay vì làm hỏng cả danh sách. Tiêu đề do người dùng đặt được bỏ ký tự điều khiển và cắt còn 200 ký tự.
- `DiscoveryError` có mã ổn định: `unauthorized` (cần kết nối lại), `forbidden`, `live_streaming_not_enabled`, `quota_exceeded`, `rate_limited`, `unavailable`, `timed_out`, `invalid_response`, `not_live`, `no_live_chat`.
- `liveChatId` của `LiveChat` là giá trị truyền cho `YouTubeConnector::connect` ở 09.03.

Studio (`apps/studio/runtime/src/youtube_connection/broadcasts.rs`):

- `list_broadcasts` đọc refresh token từ vault, đổi lấy access token mới, lưu lại refresh token nếu Google xoay vòng, rồi gọi discovery. Access token không được lưu đâu cả.
- `select_broadcast(broadcast_id)` tải lại danh sách trước khi chọn. Cửa sổ chỉ gửi ID buổi live; Studio tự tra `liveChatId` và kiểm lại buổi đó còn đang phát, nên giao diện không thể đưa vào một chat ID tùy ý.
- Lựa chọn nằm trong `ConnectionGate`. Trạng thái gửi cho cửa sổ chỉ có tiêu đề buổi live, không có chat ID. Native lấy chat ID qua `selected_live_chat()`. Ngắt kết nối xóa lựa chọn. Lựa chọn không lưu qua lần mở Studio sau vì mỗi buổi live có ID riêng.
- Các thao tác dùng chung `ConnectionGate` với kết nối, nên không chạy song song với đăng nhập hay ngắt kết nối (`youtube_connect_busy`).

## Kiểm thử

- Connector: 9 test bằng server giả (header Bearer, tham số truy vấn, buổi live/testing/không chat, mục không tin được, danh sách rỗng, tiêu đề, bảng ánh xạ lỗi, phản hồi sai hoặc quá lớn, server chết không lộ địa chỉ).
- Runtime: 8 test (liệt kê với access token mới và lý do không chọn được, xoay vòng refresh token, chưa kết nối, grant bị thu hồi giữ nguyên token, lỗi YouTube giữ mã riêng, chọn buổi live, ID do cửa sổ tự bịa hoặc buổi chưa phát không đổi lựa chọn, ngắt kết nối xóa lựa chọn, từ chối khi chưa cấu hình, ở hồ sơ Simulator hoặc khi đang bận).
- Giao diện: 5 test Node (cần kênh đã kết nối, liệt kê và chọn theo ID, danh sách rỗng, lỗi an toàn và mục sai không vẽ dở, buổi vừa kết thúc).

## Chưa làm

- Chưa thử với YouTube thật.
- Chỉ lấy trang đầu (tối đa 50 buổi). Kênh hiếm khi có nhiều buổi đang phát cùng lúc.
- Chưa kiểm live chat bằng cách đọc thử một trang tin nhắn: tính "đang hoạt động" dựa vào `lifeCycleStatus=live` và `liveChatId`. Lỗi `liveChatEnded` hoặc `liveChatDisabled` sẽ hiện ở 09.03 khi đọc chat.
- Preflight vẫn chưa coi việc đã chọn buổi live là điều kiện sẵn sàng; việc nối vào preflight làm cùng 09.03.

## Tài liệu liên quan

- [YouTube Connector plan](../PLAN.md)
- [09.01b — Kết nối trong Studio](./01b-studio-oauth-flow.md)
- [09.04a — Fixture và conformance](./04a-fixture-conformance.md)
- [liveBroadcasts.list](https://developers.google.com/youtube/v3/live/docs/liveBroadcasts/list)
