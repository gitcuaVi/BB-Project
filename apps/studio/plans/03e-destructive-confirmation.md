# 08.03e — Xác nhận hành động phá hủy phiên

- [x] Liệt kê hành động Studio làm mất dữ liệu phiên và xác nhận từng hành động trước khi gọi native IPC.
- [x] Kiểm từ chối xác nhận không gửi lệnh và xác nhận đồng ý chỉ gửi một lệnh.

Hai hành động làm mất dữ liệu phiên là **Bỏ qua vòng** (loại các câu trả lời chưa chấm) và **Kết thúc phiên thử** (đóng phiên Simulator đang mở). Cả hai hỏi bằng hộp xác nhận trước khi gửi lệnh và không đổi trạng thái khi người dùng từ chối. Phiên live không có thao tác kết thúc trong Studio ở thời điểm này; khi thêm, thao tác đó phải theo cùng quy tắc.

Các thao tác không phá hủy không hỏi lại: chuẩn bị, bắt đầu, đóng nhận đáp án, đọc lại, hủy giọng và dừng giọng khẩn cấp. Dừng khẩn cấp phải tác động ngay và có thể bật lại bằng revision guard của 05.05. Hộp xác nhận chặn luồng giao diện nên không thể có click thứ hai trong lúc chờ; sau khi đồng ý, cờ `busy` của 08.03b chặn click lặp.

Bài kiểm [round-control.test.mjs](../tests/round-control.test.mjs) xác nhận từ chối bỏ qua vòng không gửi lệnh. Bài kiểm [simulator-session.test.mjs](../tests/simulator-session.test.mjs) xác nhận từ chối không đóng phiên thử, còn đồng ý đóng đúng một lần.

## Tài liệu liên quan

- [08.03 — Live control](./03-live-control.md)
- [08.03b — Điều khiển vòng từ Studio](./03b-round-controls.md)
- [08.02w — Điều khiển phiên Simulator](./02w-simulator-session-controls.md)
