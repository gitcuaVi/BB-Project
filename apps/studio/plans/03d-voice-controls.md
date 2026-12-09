# 08.03d — Voice replay, hủy giọng và dừng khẩn cấp

- [x] Engine worker liệt kê `replay_voice` và `cancel_voice` theo state thật của vòng, cùng cursor chống thao tác cũ.
- [x] Panel có nút dừng khẩn cấp và bật lại giọng, dùng revision mute của runtime.
- [x] Kiểm replay, hủy, mute khi đang công bố, thao tác cũ và unmute.

Hủy giọng chỉ khả dụng khi vòng đang công bố; Engine đưa vòng về hiển thị kết quả. Đọc lại chỉ khả dụng khi vòng đã có kết quả được chấm, voice runtime có mặt và chưa bị mute. Cả hai đi qua cùng đường thực thi, receipt và expected state với Game Command nên double click hoặc lệnh trễ không tạo thêm job.

Dừng khẩn cấp dùng bộ điều khiển mute của 05.05 với cùng receipt và revision guard như `/control/voice-mute`. Nút gửi revision đang hiển thị; nếu một client khác đã đổi mute thì Engine từ chối bằng `voice_mute_changed` và panel đọc lại trạng thái. Thao tác này không dùng khóa kịch bản Simulator, nên vẫn dừng được giọng khi một vòng đang chạy. Mute là cài đặt runtime: restart trả về trạng thái chưa mute theo 05.05.

Bài kiểm lifecycle xác nhận mute đang công bố đưa vòng về hiển thị kết quả, ẩn đọc lại, chặn đọc lại bằng `invalid_transition` và mở lại sau unmute. Bài kiểm khác xác nhận cursor cũ bị từ chối sau mỗi lần replay/hủy.

## Tài liệu liên quan

- [08.03 — Live control](./03-live-control.md)
- [08.03b — Điều khiển vòng từ Studio](./03b-round-controls.md)
- [05.05 — Emergency voice mute](../../../crates/local-api/plans/05-emergency-voice-mute.md)
- [ADR 0029](../../../docs/decisions/0029-runtime-voice-mute-control.md)
