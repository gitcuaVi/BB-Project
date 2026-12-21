# 09.05 — Nối chat YouTube vào Studio và Engine

- [x] Studio cấp access token cho transport: đổi refresh token trong vault, giữ access token trong bộ nhớ tới trước hạn 2 phút, lưu refresh token mới nếu Google xoay vòng.
- [x] Đưa event vào Engine qua `NativeEventIngress`: chuẩn hóa, dedup bền, cửa sổ đáp án và chấm điểm do Engine quyết định ([ADR 0057](../../../docs/decisions/0057-native-platform-ingress.md)).
- [x] Bắt đầu phiên Live với bộ câu hỏi đã chọn và buổi live đã chọn ở [09.02](./02-live-discovery.md); tham gia lại phiên đang mở nếu có.
- [x] Nút Bắt đầu và Dừng đọc chat, trạng thái, bộ đếm và lỗi dễ hiểu trong cửa sổ Studio.
- [x] Health của connector (kết nối, đang thử lại, hết quota, cần kết nối lại) hiển thị trên Studio.
- [ ] Lưu cursor để resume sau khi khởi động lại. Hoãn có lý do: dedup bền của Engine loại tin lặp.
- [ ] Gọi thử với YouTube thật.

## Luồng

1. Người điều khiển kết nối kênh (09.01b) và chọn buổi live (09.02).
2. **Bắt đầu đọc chat** (`start_youtube_live`): kiểm kênh đã kết nối, đã chọn buổi live, có OAuth client; đặt connector là sẵn sàng; mở hoặc tham gia phiên cho bộ câu hỏi đã chọn; chạy vòng đọc chat trên một task.
3. Người điều khiển dùng các nút điều khiển vòng sẵn có (chuẩn bị, bắt đầu, đóng). Bình luận trong cửa sổ đáp án được Engine chấm; người trả lời đúng sớm nhất theo đồng hồ monotonic của Engine thắng.
4. Vòng đọc chat dừng khi: buổi live kết thúc (`ended`), người điều khiển bấm Dừng (`stopped`), lỗi cần người dùng như hết quyền hoặc API đổi dạng (`failed`), hoặc phiên chơi đã đóng (`failed`, `session_closed`). Dừng đọc chat không đóng phiên.

## Thiết kế

- `crates/local-api/src/commands/native_ingress.rs`: `NativeEventIngress` gắn một nền tảng; trả `NativeIngestOutcome`.
- `apps/studio/runtime/src/youtube_live/`: `YoutubeLive` (trạng thái dùng chung, một chat tại một thời điểm), `EngineSink` (giao event, đếm kết quả, backpressure tối đa 5 giây mỗi event), `CachedTokens` (token cho transport), `google_chat_transport`.
- Dừng hủy cả vòng đang đợi HTTP bằng `select!`. Hủy giữa lúc giao event an toàn vì cursor chưa commit và Engine dedup.
- `apps/studio/src-tauri/src/youtube_live.rs`: ba lệnh `youtube_live_status`, `start_youtube_live`, `stop_youtube_live`. Cửa sổ chỉ gửi yêu cầu bắt đầu hoặc dừng; ID chat do native lấy từ lựa chọn đã kiểm ở 09.02.
- Hồ sơ Simulator không có phần này (`youtube_live_parts()` trả `None`) và mục giao diện bị ẩn.

## Kiểm thử

- Tích hợp với Engine thật ở hồ sơ Live (6 test): bình luận đúng của Lan được chấm và xếp hạng 1, bình luận sai của Minh được tính nhưng không đúng, cùng một bình luận gửi lại sau reconnect chỉ tính một lần, `on_finish` chạy đúng một lần với trạng thái cuối; chưa sẵn sàng thì bị từ chối và reader vẫn idle; bắt đầu lần hai khi đang đọc bị từ chối và Dừng kết thúc ở `stopped`; phiên đang mở thuộc phòng khác dừng reader với `session_source_conflict`; comment ngoài phòng đã chọn bị bỏ và `stop_and_wait` đợi reader dừng hẳn; hồ sơ Simulator không có phần đọc chat.
- Vòng chạy: thêm test Engine bận được đọc lại đúng trang không mất hay lặp event.
- Cấp token (6 test): dùng lại token tới gần hết hạn, token sống ngắn hơn biên độ thì đổi liên tục, `invalidate`, refresh token xoay vòng, lỗi cần kết nối lại hay lỗi mạng đều ánh xạ đúng và giữ nguyên token đã lưu.
- Giao diện (8 test): chỉ bắt đầu được khi đã kết nối và chọn buổi live, ẩn ở Simulator, bắt đầu và dừng, lỗi bắt đầu không lộ giá trị lạ, mọi cách dừng đều có hướng dẫn, trạng thái sai không bật nút, làm mới khi lấy lại focus.

## Rà soát bảo mật

Đã rà soát bằng security-reviewer: không có lỗi CRITICAL. Đã sửa:

- **Cờ "connector sẵn sàng" (HIGH):** bấm Bắt đầu lần hai không còn hạ cờ khi đang đọc; mọi cách vòng đọc kết thúc (hết live, dừng, lỗi, panic) hạ cờ lại, nên không thể mở phiên mới mà không qua kiểm tra; Ngắt kết nối dừng vòng đọc trước khi xóa token.
- **Engine bận (HIGH):** `SinkError` tách `Busy` và `Closed`. Engine đầy quá 5 giây không còn làm rơi trang và dừng reader; vòng chạy không commit cursor, chờ 2 giây rồi đọc lại đúng trang (Engine dedup). Chỉ `Closed` mới dừng, và status nói rõ lý do (`session_closed`, `session_source_conflict`, `engine_unavailable`).
- **Stop bị mất khi đang bắt đầu (MEDIUM):** đăng ký tín hiệu hủy ngay sau khi chiếm chỗ, trước mọi bước chờ.
- **Panic làm kẹt trạng thái (MEDIUM):** một task giám sát luôn đưa phase về trạng thái cuối và gọi `on_finish`.
- **Phiên đang mở thuộc phòng khác (MEDIUM):** event ngoài phòng đã chọn bị bỏ và đếm; `source_conflict` dừng reader với mã riêng thay vì đọc tiếp và vứt từng comment.
- **Token xoay vòng sau khi ngắt kết nối (MEDIUM):** chỉ ghi refresh token mới nếu entry vẫn còn.
- **Nhịp tối thiểu:** nâng từ 1 lên 3 giây để một giờ live không ngốn hơn 6.000 đơn vị quota.
- **Tên hiển thị rỗng (LOW):** thay bằng "Khán giả YouTube" để người xem vẫn chơi được; định danh vẫn là channel ID.

Không làm: giới hạn số lần thử lại. Quota ngày hết thì thử lại mỗi 15 phút và mạng đứt thì thử lại với backoff là hành vi mong muốn cho một buổi live dài; giao diện hiển thị rõ lỗi đang xảy ra và người điều khiển có nút Dừng. Cũng chưa gộp các lần refresh đồng thời: chỉ có một vòng đọc nên không có hai bên cùng gọi.

## Giới hạn đã biết

- Chưa thử với YouTube thật. Quota, độ trễ chat và chất lượng dữ liệu cần đo khi có kênh test ([ADR 0056](../../../docs/decisions/0056-youtube-chat-polling-transport.md)).
- Phiên đang mở được dùng lại mà không kiểm bộ câu hỏi của nó có trùng bộ đang chọn hay không.
- Chỉ một nguồn mỗi phiên (YouTube); Facebook và TikTok cần 03.08. Cờ connector sẵn sàng là một cờ chung và phải đổi thành trạng thái theo từng nền tảng khi có connector thứ hai.
- Event `connector_status` chưa được gửi vào Engine, nên Overlay chưa hiển thị trạng thái kết nối; Studio hiển thị health qua cửa sổ điều khiển.

## Tài liệu liên quan

- [YouTube Connector plan](../PLAN.md)
- [09.03 — Transport chat và vòng chạy](./03-chat-transport.md)
- [09.02 — Live discovery](./02-live-discovery.md)
- [ADR 0057](../../../docs/decisions/0057-native-platform-ingress.md)
- [ADR 0056](../../../docs/decisions/0056-youtube-chat-polling-transport.md)
