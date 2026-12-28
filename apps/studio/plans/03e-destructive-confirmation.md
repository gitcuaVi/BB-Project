# 08.03e — Xác nhận hành động phá hủy phiên

- [x] Liệt kê hành động Studio làm mất dữ liệu phiên và xác nhận từng hành động trước khi gọi native IPC.
- [x] Kiểm từ chối xác nhận không gửi lệnh và xác nhận đồng ý chỉ gửi một lệnh.

Hai hành động làm mất dữ liệu phiên là **Bỏ qua vòng** (loại các câu trả lời chưa chấm) và **Kết thúc phiên thử** (đóng phiên Simulator đang mở). Cả hai hỏi bằng hộp xác nhận trước khi gửi lệnh và không đổi trạng thái khi người dùng từ chối. Phiên live không có thao tác kết thúc trong Studio ở thời điểm này; khi thêm, thao tác đó phải theo cùng quy tắc.

Các thao tác không phá hủy không hỏi lại: chuẩn bị, bắt đầu, đóng nhận đáp án, đọc lại, hủy giọng và dừng giọng khẩn cấp. Dừng khẩn cấp phải tác động ngay và có thể bật lại bằng revision guard của 05.05. Hộp thoại thuộc cửa sổ Studio nên cửa sổ không nhận click hay phím tắt trong lúc chờ. Sau khi đồng ý, cờ `busy` của 08.03b chặn click lặp, và lệnh dùng cursor lấy trước khi hỏi nên Engine từ chối nếu vòng đã đổi trong lúc đó.

**Sửa ngày 2026-12-22:** trong app thật, `tauri-plugin-dialog` thay `window.confirm` bằng hàm bất đồng bộ gọi lệnh `message`. Shell không `await` và cửa sổ chưa có quyền gọi lệnh này, nên cả năm nút cần xác nhận (kể cả thu hồi khóa OpenAI, ngắt YouTube và khôi phục cài đặt) chạy ngay mà không hỏi. Giờ mọi chỗ đều `await` và chỉ chạy khi kết quả đúng là `true`; capability `confirmation` cấp riêng `dialog:allow-message` cho cửa sổ chính. [confirmation.test.mjs](../tests/confirmation.test.mjs) giữ hai điều kiện đó, và các test cũ giả lập `confirm` bất đồng bộ như app thật.

**Đổi ngày 2026-12-28:** câu hỏi hiện trong trang qua `shell/confirmation.js` thay cho hộp thoại của Windows, và capability `confirmation` đã bỏ. Mỗi câu hỏi ghi rõ điều sẽ mất và tên thao tác ngay trên nút. Escape và **Quay lại** không gửi lệnh. [confirmation.test.mjs](../tests/confirmation.test.mjs) kiểm cả năm chỗ đều chờ câu trả lời. [ADR 0061](../../../docs/decisions/0061-studio-flat-look.md)

Khi cửa sổ nhận lại focus, panel Simulator đọc lại trạng thái. Lượt đọc đó không khóa nút và bị bỏ nếu có hành động bắt đầu sau nó; trước khi sửa, nó nuốt mất lệnh **Kết thúc phiên thử** vừa được đồng ý.

Bài kiểm [round-control.test.mjs](../tests/round-control.test.mjs) xác nhận từ chối bỏ qua vòng không gửi lệnh. Bài kiểm [simulator-session.test.mjs](../tests/simulator-session.test.mjs) xác nhận từ chối không đóng phiên thử, còn đồng ý đóng đúng một lần.

## Tài liệu liên quan

- [08.03 — Live control](./03-live-control.md)
- [08.03b — Điều khiển vòng từ Studio](./03b-round-controls.md)
- [08.02w — Điều khiển phiên Simulator](./02w-simulator-session-controls.md)
