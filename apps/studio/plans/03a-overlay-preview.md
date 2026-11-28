# 08.03a — Xem trước Overlay trong Studio

- [x] Mở cửa sổ xem trước 9:16 từ cửa sổ chính và hiển thị state của Engine hiện tại.
- [x] Giới hạn credential xem trước ở luồng state. Cửa sổ xem trước chạy im lặng và không tham gia xác nhận phát âm trên OBS.
- [x] Kiểm hiển thị, giới hạn quyền và đóng mở lại cửa sổ.

Cửa sổ xem trước dùng bundle Overlay trên Local API của hồ sơ Studio đang chạy. Credential chỉ sống trong runtime hiện tại. Nút xem trước mở một cửa sổ riêng và đưa cửa sổ đó lên trước trong các lần bấm tiếp theo.

Bài kiểm runtime xác nhận snapshot và cập nhật phiên qua WebSocket thật, các đường điều khiển và voice trả 403 khi dùng credential xem trước, và credential hết hiệu lực sau restart. Bài kiểm shell xác nhận một lần mở trong khi lệnh đang xử lý và có thể thử lại khi gặp lỗi.

Đã kiểm trên Windows với WebView2 và bundle production trong hồ sơ Simulator. Cửa sổ xem trước nhận snapshot, dùng lại cùng cửa sổ khi bấm lần nữa, đóng và mở lại độc lập. Studio thoát bình thường khi cửa sổ xem trước còn mở.

## Tài liệu liên quan

- [08.03 — Live control](./03-live-control.md)
- [07.02 — State sync](../../overlay/plans/02-state-sync.md)
- [08.02r — Kiểm Browser Source](./02r-obs-browser-source-connection.md)
- [ADR 0051 — Credential chỉ đọc cho cửa sổ xem trước](../../../docs/decisions/0051-studio-overlay-preview.md)
