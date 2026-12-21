# 09.03 — Transport chat và vòng chạy

- [x] Transport HTTP thật cho live chat bằng `liveChatMessages.list` ([ADR 0056](../../../docs/decisions/0056-youtube-chat-polling-transport.md)).
- [~] `liveChatMessages.streamList`: chưa dùng. Tài liệu chỉ mô tả gRPC; khung dữ liệu REST không có trong tài liệu nên chờ gọi thử với kênh thật.
- [x] Parse text message và author details; resume bằng page token (đã có từ [09.04a](./04a-fixture-conformance.md)).
- [x] Reconnect, backoff và xử lý quota.

## Transport

`HttpChatTransport` (`src/chat_transport`) implement `ChatTransport` bằng `GET /youtube/v3/liveChat/messages`:

- Token trong header `Authorization`, không trong URL. Chỉ HTTPS, không proxy, không theo redirect, timeout 20 giây, trang tối đa 4 MiB.
- `AccessTokenSource` cấp token. Gặp 401, transport gọi `invalidate()`, lấy token mới và gọi lại đúng một lần; lần hai vẫn 401 thì trả lỗi để dừng và yêu cầu kết nối lại.
- Lỗi HTTP thành `TransportError` có `status`, `reason` của YouTube và `Retry-After` (giây, kẹp một giờ). `map_transport_error` có sẵn đổi sang mã ổn định của connector-core.
- Phản hồi không đọc được hoặc quá lớn trả lý do `invalidResponse`, ánh xạ thành `platform_changed` (không thử lại vô hạn).

## Vòng chạy

`run_live_chat` (`src/runner.rs`) điều khiển một buổi live:

1. Kết nối từ cursor đã commit, đọc một trang, giao cho `EventSink`, rồi commit cursor. Cursor chỉ commit sau khi sink xác nhận đã nhận bền vững; sink từ chối thì dừng với `SinkFailed` và trang đó vẫn chưa commit nên lần sau được đọc lại.
2. Chờ theo `pollingIntervalMillis` của YouTube (mặc định 5 giây, kẹp 1–60 giây).
3. Lỗi tạm thời: backoff 0,5 → 30 giây (nhân đôi, jitter 20%), tôn trọng `Retry-After`, rồi kết nối lại từ cursor đã commit. Một trang tốt đặt lại bộ đếm. Cùng một sự cố chỉ báo health một lần.
4. Hết quota ngày (`quotaExceeded`): chờ 15 phút rồi thử lại, health `reconnecting` với mã `quota_exceeded`.
5. Dừng và báo lý do: `LiveEnded` (chat kết thúc, mọi event đã giao), `Cancelled`, `Failed(mã)` cho lỗi cần người dùng (hết quyền, API đổi dạng) hoặc `SinkFailed`.

Vòng chạy không ngủ và không random; `RunnerEnv` cấp việc chờ và mẫu jitter nên test chạy tức thì.

## Kiểm thử

- Transport: 7 test bằng server giả (header và tham số truy vấn, thay token khi 401 đúng một lần, không có token thì không gọi, reason và Retry-After, phản hồi sai hoặc quá lớn, server chết không lộ địa chỉ hay token).
- Vòng chạy: 13 test (nhịp theo YouTube, commit sau khi giao, reconnect không thiếu không lặp, backoff và đặt lại, 401 dừng, quota, rate limit, chat đã kết thúc, sink lỗi, hủy, resume, trang rỗng, API đổi dạng, kẹp nhịp).

## Chưa làm (09.05 — nối vào Studio)

- Studio implement `AccessTokenSource`: refresh token từ vault, giữ access token đến gần hết hạn.
- Sink chuẩn hóa event (`normalize_event` với `ReceiveStamp` monotonic) và đưa vào Engine. Ingress của Studio hiện chỉ nhận Simulator.
- Bắt đầu phiên ở chế độ Live với buổi live đã chọn ở [09.02](./02-live-discovery.md), và nối vào preflight.
- Lưu cursor để resume sau khi khởi động lại Studio.
- Hiển thị health và quota trên Studio (phần còn lại của 09.04).
- Gọi thử với YouTube thật: đo quota thực tế, độ trễ chat và thử `streamList`.

## Tài liệu liên quan

- [YouTube Connector plan](../PLAN.md)
- [ADR 0056](../../../docs/decisions/0056-youtube-chat-polling-transport.md)
- [09.02 — Live discovery](./02-live-discovery.md)
- [Connector Core](../../connector-core/PLAN.md)
