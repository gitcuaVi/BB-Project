# 0055 — Một phiên live nhận event từ nhiều nền tảng

## Bối cảnh

Sản phẩm sẽ live đồng thời trên YouTube, Facebook và TikTok. Hiện tại:

- `ParticipantKey` đã gồm `(platform, user_id)`, nên cùng một ID ở hai nền tảng là hai người chơi khác nhau.
- Thứ tự "ai nhanh nhất" dựa vào `local_received_at` do runtime đóng dấu bằng monotonic clock khi nhận event ([ADR 0015](./0015-bounded-event-ingestion.md)). Timestamp của nền tảng chỉ để audit, nên độ trễ khác nhau giữa các nền tảng không làm lệch thứ tự.
- Dedup theo `(platform, event_id)` ([ADR 0016](./0016-durable-event-idempotency.md)).
- Local API ingress chỉ giữ **một** nguồn `(platform, room)` mỗi session; nguồn khác trả `source_conflict` ([ADR 0025](./0025-simulator-event-ingress.md)).

Chỉ điểm cuối cùng là giới hạn thật. Phần còn lại của kiến trúc đã đúng cho nhiều nền tảng.

## Quyết định

1. **Một vòng chơi chung.** Cả ba nền tảng thấy cùng câu hỏi, cùng cửa sổ trả lời và cùng kết quả. Overlay không tách theo nền tảng.
2. **Một người thắng chung** cho mỗi vòng, theo `local_received_at` của Engine. Không có người thắng riêng từng nền tảng. Không dùng timestamp của nền tảng để xếp hạng.
3. **Người chơi gắn với nền tảng.** Giữ `ParticipantKey = (platform, user_id)`. Không gộp danh tính giữa các nền tảng vì không có định danh chung đáng tin cậy.
4. **Bảng xếp hạng gộp** mọi nền tảng, mỗi dòng mang nhãn nền tảng. Voice và Overlay đọc tên kèm nền tảng khi cần phân biệt.
5. **Mỗi nguồn là một `(platform, room)`, tối đa một phòng cho mỗi nền tảng trong một phiên**, với `EventIngestion` riêng (queue, quarantine, backpressure riêng) để một nền tảng chậm hoặc lỗi không chặn nền tảng khác. Phòng thứ hai trên cùng nền tảng bị từ chối (`source_conflict`). Worker xử lý và drain từng event ngay khi nhận, nên thứ tự xử lý là thứ tự nhận mà không cần hợp nhất các queue.
6. **Connector cô lập.** Một connector lỗi chuyển health của nguồn đó sang degraded/disconnected; phiên và các nguồn khác tiếp tục. Engine không tự dừng vòng vì một nguồn mất kết nối, nhưng Studio hiển thị rõ nguồn nào đang mất.
7. **Mỗi nền tảng bật độc lập** bằng cấu hình của phiên. TikTok chỉ bật khi có quyền truy cập hợp lệ theo [AGENTS.md](../../AGENTS.md); Facebook chỉ bật sau khi 17.01 xác nhận quyền.
8. **Thêm giá trị `facebook` vào `Platform`** là thay đổi contract. Làm trong work package Facebook (17.02), cùng commit với schema, fixture, generated types, contract tests, migration SQLite mới (CHECK của `platform` không sửa được trong migration đã phát hành) và Rust enum. Không thêm sớm khi chưa có connector.

## Phương án đã cân nhắc

- **Người thắng riêng từng nền tảng:** cần ba cuộc chấm song song, voice đọc ba lần và Overlay phức tạp. Không phù hợp với một chương trình live phát đồng thời.
- **Gộp danh tính theo tên hiển thị:** tên trùng và dễ giả mạo; vi phạm quy tắc không dùng display name làm định danh.
- **Xếp hạng theo timestamp nền tảng:** mỗi nền tảng có độ trễ và độ phân giải khác nhau, và client có thể điều khiển được một phần. Không chọn.
- **Một queue chung cho mọi nguồn:** một nền tảng burst sẽ đẩy event của nền tảng khác ra khỏi queue. Không chọn.
- **Chạy ba phiên Studio riêng:** không có bảng xếp hạng chung và phải ghép ba luồng OBS. Không chọn.

## Hệ quả

- [03.08](../../crates/game-engine/plans/08-multi-source-ingress.md) đã mở ingress cho nhiều nền tảng trong một phiên. Studio 08.05 (cờ sẵn sàng và health theo nền tảng, panel nguồn) đã xong ngày 2026-12-22. Còn thiếu connector thứ hai (Facebook, TikTok).
- Studio hiển thị health từng nguồn qua `connectors` của state stream (08.05); contract không đổi.
- Persistence đã lưu `platform` ở mọi bảng liên quan nên không cần đổi schema cho đa nguồn, trừ migration thêm `facebook`.
- Safe area Overlay hiện có preset theo nền tảng; khi live nhiều nền tảng cần preset hợp nhất lấy vùng an toàn lớn nhất của các nền tảng đang bật.
- Quyết định 1–4 là mặc định đề xuất của kỹ thuật. Chủ sản phẩm cần xác nhận trước khi 03.08 bắt đầu.

## Trạng thái

Đang triển khai (2026-12-21). Chủ sản phẩm yêu cầu làm 03.08 sau khi đọc ADR này, và [03.08](../../crates/game-engine/plans/08-multi-source-ingress.md) đã hoàn tất theo các điểm 5–6. Các điểm 1–4 (một người thắng chung, người chơi tách theo nền tảng, bảng xếp hạng gộp) vẫn là mặc định kỹ thuật chưa được xác nhận riêng; đổi chúng ảnh hưởng Domain và Overlay, không ảnh hưởng ingress.

## Tài liệu liên quan

- [03.08 — Ingress nhiều nguồn](../../crates/game-engine/plans/08-multi-source-ingress.md)
- [Facebook Connector](../../crates/connector-facebook/PLAN.md)
- [TikTok Connector](../../crates/connector-tiktok/PLAN.md)
- [ADR 0015](./0015-bounded-event-ingestion.md)
- [ADR 0016](./0016-durable-event-idempotency.md)
- [ADR 0025](./0025-simulator-event-ingress.md)
