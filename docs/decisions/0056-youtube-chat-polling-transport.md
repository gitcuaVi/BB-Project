# 0056 — Transport chat YouTube: polling `liveChatMessages.list` trước, `streamList` sau

## Bối cảnh

Kế hoạch ban đầu dùng `liveChatMessages.streamList`. Khi viết transport (09.03), tài liệu chính thức cho thấy:

- `streamList` được mô tả đầy đủ chỉ ở dạng gRPC (`StreamList` trả về `stream LiveChatMessageListResponse`). Đường REST (`GET /youtube/v3/liveChat/messages/stream`) tồn tại theo gRPC transcoding nhưng **tài liệu không nêu khung dữ liệu** (mảng JSON, NDJSON hay từng đối tượng), nên không thể cài đúng nếu chưa gọi thử thật.
- gRPC cần thêm `tonic`, `prost` và bước sinh code từ `.proto` (cần `protoc`), một nhóm dependency lớn mà workspace chưa có.
- Mỗi luồng `streamList` tự đóng sau khoảng 10 giây; phải mở lại bằng `nextPageToken`. Phản hồi không có `pollingIntervalMillis`.
- `liveChatMessages.list` có tài liệu REST đầy đủ, trả `nextPageToken` và `pollingIntervalMillis`. Cả hai method tốn 5 đơn vị quota mỗi lần gọi; hạn mức mặc định là 10.000 đơn vị mỗi ngày cho cả project.

## Quyết định

1. Transport thật đầu tiên là **polling `liveChatMessages.list`** qua REST, bằng `reqwest` đã có trong workspace. Nó cắm vào port `ChatTransport` sẵn có; mapping, resume bằng page token và dedup không đổi.
2. Nhịp gọi theo `pollingIntervalMillis` của YouTube (mặc định 5 giây khi thiếu, kẹp trong 1–60 giây). Studio không tự gọi nhanh hơn.
3. `streamList` giữ nguyên làm đích nâng cấp: chỉ cần một `ChatTransport` mới sau khi đã gọi thử với kênh thật để xác nhận khung dữ liệu, số lần mở lại và chi phí quota. Không cần đổi connector hay Engine.
4. Quota được coi là tình huống bình thường, không phải lỗi hỏng: `quotaExceeded` làm connector chờ 15 phút rồi thử lại (quota đặt lại lúc nửa đêm giờ Thái Bình Dương) và báo health để Studio hiển thị.

## Phương án đã cân nhắc

- **gRPC với `tonic`:** đúng tài liệu nhưng thêm dependency lớn và cần `protoc` trong CI; chưa có lý do đủ mạnh khi polling đáp ứng nhu cầu.
- **REST `streamList` đoán khung:** nếu đoán sai, lỗi chỉ lộ khi live thật. Không chọn.

## Hệ quả

- Với nhịp 5 giây, một giờ live tốn khoảng 720 lần gọi, tức khoảng 3.600 đơn vị quota. Hạn mức mặc định chỉ đủ khoảng 2,7 giờ live mỗi ngày cho cả project. Trước khi phát hành rộng phải xin tăng quota từ Google hoặc chuyển sang `streamList` nếu nó rẻ hơn khi đo thật.
- Độ trễ chat tối đa bằng nhịp polling (thường 5 giây) cộng thời gian xử lý. Với trò chơi có cửa sổ trả lời, người xem nên được nhắc rằng chat YouTube có độ trễ; thứ tự người nhanh nhất vẫn tính theo lúc Studio nhận event (ADR 0015).
- Chưa kiểm với YouTube thật. Số liệu quota ở trên lấy từ tài liệu, cần đo lại.

## Trạng thái

Chấp nhận cho 09.03 (2026-12-21).

## Tài liệu liên quan

- [09.03 — Transport chat và vòng chạy](../../crates/connector-youtube/plans/03-chat-transport.md)
- [ADR 0015 — Ingestion có giới hạn](./0015-bounded-event-ingestion.md)
- [liveChatMessages.list](https://developers.google.com/youtube/v3/live/docs/liveChatMessages/list)
- [liveChatMessages.streamList](https://developers.google.com/youtube/data/reference/rest/v3/liveChatMessages/streamList)
