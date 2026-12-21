# 09.04a — Fixture, conformance và reconnect không cần credential

- [x] Đưa `connector-youtube` vào Cargo workspace để crate được biên dịch, lint và chạy test trong CI.
- [x] Fixture ba trang theo dạng `liveChatMessageListResponse`: text, Super Chat, thành viên mới, tin bị xóa, hai người cùng tên hiển thị, thứ tự đến khác thứ tự đăng và kết thúc chat.
- [x] Chạy bộ conformance chung của connector-core: normalize, `event_id` ổn định, cursor mỗi lô, resume không mất event, mapping xác định.
- [x] Kiểm mất mạng giữa chừng, lỗi 503, trang sai dạng và resume từ mọi cursor đã commit.
- [x] Sửa: `publishedAt` dạng `…+00:00` của YouTube bị core bỏ vì contract chỉ nhận hậu tố `Z`.

Trước gói này crate có mapping, resume bằng page token và ánh xạ lỗi nhưng không thuộc workspace, nên chưa từng được biên dịch hay kiểm thử. Khi đưa vào, chỉ một lint (`manual_async_fn`) cần sửa.

Fixture được dựng theo tài liệu tham chiếu YouTube Data API, chưa phải bản ghi từ một buổi live thật. Ghi fixture thật cần OAuth (09.01) và một broadcast thật; khi có, thay hoặc bổ sung vào `tests/fixtures/` và giữ nguyên các bài kiểm. Transport giả trả trang theo page token và có thể chèn lỗi cho đúng một token, nên reconnect là xác định.

Kết quả chính: định danh người chơi là `authorDetails.channelId`, hai kênh cùng tên "Lan" là hai người; tin bị xóa bị bỏ qua có đếm; lỗi mạng hoặc 503 giữ page token nên lần gọi lại lấy đúng trang đó và không gọi lại trang trước; trang sai dạng trả `platform_changed` và không tiến token; `chatEndedEvent` hoặc `offlineAt` khiến lần đọc sau trả `live_ended` mà không gọi API. Connector giữ thứ tự nền tảng và timestamp gốc; sắp xếp theo thời gian nhận vẫn là việc của Engine. `Debug` của connector không chứa chat ID, page token, channel ID hay nội dung chat.

Sửa timestamp: mapping đổi hậu tố `+00:00` thành `Z`. Offset khác 0 giữ nguyên để core loại theo quy tắc chung, vì đổi sang UTC cần cộng trừ giờ và YouTube không dùng dạng này trong tài liệu. Bộ conformance không bắt được lỗi này vì timestamp sai dạng chỉ bị bỏ kèm `Adjustment`, không bị từ chối; bài kiểm riêng `youtube_offset_timestamps_are_kept_as_utc_instead_of_dropped` giữ hồi quy.

Chưa làm trong gói này: OAuth (09.01), chọn broadcast và lấy `liveChatId` (09.02), transport HTTP thật (09.03, đã làm bằng polling `liveChatMessages.list`), trường health/quota trên UI Studio (phần còn lại của 09.04).

## Tài liệu liên quan

- [YouTube Connector plan](../PLAN.md)
- [Connector Core plan](../../connector-core/PLAN.md)
- [Platform Event contract](../../../contracts/plans/01-platform-event.md)
