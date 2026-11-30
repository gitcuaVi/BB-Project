# 08.03b — Điều khiển vòng từ Studio

- [x] Hiển thị trạng thái phiên và vòng cùng các thao tác khả dụng theo trạng thái của Engine.
- [x] Gửi lệnh chuẩn bị câu tiếp theo, bắt đầu, đóng nhận đáp án và bỏ qua vòng qua Engine worker.
- [x] Kiểm lệnh cũ, thao tác lặp và vòng chưa hoàn tất sau restart.

Panel đọc trạng thái qua native IPC trong hồ sơ hiện tại. Mỗi thao tác mang ID phiên, revision phiên và sequence vòng đang hiển thị. Worker kiểm lại bộ định danh này trước khi gửi Game Command. Bỏ qua vòng có xác nhận vì sẽ loại các câu trả lời chưa chấm. Panel cũng có thể điều khiển phiên đang mở trong hồ sơ Simulator.

Bài kiểm lifecycle xác nhận lệnh cũ bị từ chối ngay cả khi vòng mới quay lại cùng phase. Khi khởi động lại với vòng chưa hoàn tất và chưa chấm, Engine cho phép bỏ qua vòng đó. Bài kiểm shell xác nhận nút theo trạng thái và chặn click lặp khi lệnh đang xử lý.

## Tài liệu liên quan

- [08.03 — Live control](./03-live-control.md)
- [05.03 — Command API](../../../crates/local-api/plans/03-command-api.md)
- [03.02 — Round state](../../../crates/game-engine/plans/02-round-state.md)
- [ADR 0052 — Kiểm vị trí vòng trong Engine worker](../../../docs/decisions/0052-studio-round-controls.md)
