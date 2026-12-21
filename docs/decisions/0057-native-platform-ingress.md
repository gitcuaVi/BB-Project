# 0057 — Connector trong tiến trình đưa event vào Engine qua ingress native

## Bối cảnh

[ADR 0025](./0025-simulator-event-ingress.md) dành HTTP ingress `POST /control/events` cho Simulator và nói rằng connector production sẽ gọi `EngineHandle` trong tiến trình. Khi nối connector YouTube (09.05) cần quyết định cụ thể: đường vào nào, ai đóng dấu thời gian, và điều gì cho phép bắt đầu phiên Live.

## Quyết định

1. **`NativeEventIngress`** (Local API) là đường vào duy nhất của connector trong tiến trình. Nó nhận `InboundEvent` do connector map, chuẩn hóa bằng `normalize_event`, rồi gửi qua cùng worker, hàng đợi có giới hạn và dedup bền vững mà Simulator dùng. Không mở thêm route HTTP và không có route ghi event nào mới ở Live.
2. **Mỗi ingress gắn cứng một nền tảng.** Ingress YouTube chỉ gửi `platform = youtube`; worker từ chối nền tảng hoặc phòng khác (`wrong_source`, `source_conflict`). Cửa sổ Studio không có lệnh nào gửi event.
3. **Đồng hồ là của Engine.** `local_received_at` do worker đóng dấu bằng monotonic clock khi nhận ([ADR 0015](./0015-bounded-event-ingestion.md)); timestamp của YouTube chỉ để audit. Thứ tự người nhanh nhất vì vậy không phụ thuộc độ trễ chat của YouTube.
4. **Kết quả được phân loại cho connector** (`NativeIngestOutcome`): `Accepted`, `Duplicate`, `Rejected(mã)`, `Invalid(mã)`, `Backpressure`, `Unavailable`. Event bị Engine từ chối vì ngoài cửa sổ đáp án là bình thường và chỉ được đếm. Phiên đã đóng (`no_active_session`, `session_not_active`, `recovery_required`) làm vòng đọc chat dừng thay vì đọc tiếp vào hư không. `Backpressure` thử lại cùng event tối đa 5 giây rồi dừng.
5. **Preflight có nghĩa "connector sẵn sàng".** Ở chế độ Live, bước kiểm connector đạt khi đã kết nối kênh và chọn buổi live (`StudioRuntime::set_connector_ready`). Lệnh bắt đầu đọc chat đặt cờ này trước khi mở phiên và hạ lại nếu việc bắt đầu thất bại. Các điều kiện còn lại (bộ câu hỏi, giọng đọc, OBS) vẫn do preflight hiện có quyết định.
6. **Bắt đầu đọc chat mở hoặc tham gia lại phiên.** Nếu đã có phiên mở (ví dụ sau khi khởi động lại Studio), việc đọc chat gắn vào phiên đó và giữ điểm. Dừng đọc chat không đóng phiên; người điều khiển quyết định kết thúc phiên.
7. **Cursor chưa được lưu bền.** Sau khi khởi động lại, trang đầu có thể lặp vài tin gần nhất; dedup bền của Engine loại những tin đã nhận. Lưu cursor để giảm trùng là tối ưu về sau, không ảnh hưởng tính đúng.

## Phương án đã cân nhắc

- **Connector gọi HTTP ingress qua loopback:** thêm bề mặt ghi state cho cả Live, cần token control trong connector và độ trễ không cần thiết. Không chọn.
- **Để connector tự chuẩn hóa và đóng dấu:** phân tán quy tắc chuẩn hóa và cho connector chạm vào đồng hồ của Engine. Không chọn.
- **Luôn coi connector là sẵn sàng khi có token:** cho phép bắt đầu phiên khi chưa chọn buổi live. Không chọn.

## Hệ quả

- Thêm một nguồn thứ hai (Facebook, TikTok) vào cùng phiên cần [03.08](../../crates/game-engine/plans/08-multi-source-ingress.md): ingress hiện giữ một `(platform, room)` mỗi phiên.
- Cờ `set_connector_ready` là trạng thái chung của Studio; khi có nhiều connector phải đổi thành tập trạng thái theo nền tảng.

## Trạng thái

Chấp nhận cho 09.05 (2026-12-21).

## Tài liệu liên quan

- [09.05 — Nối YouTube vào Studio và Engine](../../crates/connector-youtube/plans/05-studio-live-chat.md)
- [ADR 0015](./0015-bounded-event-ingestion.md)
- [ADR 0016](./0016-durable-event-idempotency.md)
- [ADR 0025](./0025-simulator-event-ingress.md)
- [ADR 0055](./0055-multi-platform-sessions.md)
