# 08.02x — Chạy vòng thử từ cửa sổ Simulator

- [x] Nhập một câu trả lời giả lập và chạy một vòng trong phiên thử đang mở.
- [x] Dùng lệnh và ingress của Engine worker, chờ cửa sổ nhận đáp án và đọc kết quả đã lưu.
- [x] Kiểm chấm điểm, event lặp và lệnh mang ID phiên cũ bằng runtime thật.

Mở Studio với `--simulator`, chọn bộ câu hỏi đã cài và bắt đầu phiên thử. Nhập câu trả lời của người xem giả lập rồi bấm **Chạy vòng thử**. Studio chuẩn bị câu hỏi tiếp theo trong gói đã ghim vào phiên. Kịch bản gửi cùng một event hai lần để kiểm dedup. Kết quả hiển thị số câu trả lời đã nhận, số người trả lời đúng và việc bỏ qua event lặp. Có thể xem câu hỏi và diễn tiến trên Browser Source của hồ sơ thử.

Studio giới hạn một kịch bản đang chạy. Mỗi lần chạy tạo ID riêng, và ingress kiểm ID phiên cùng ID vòng ngay trong worker trước khi nhận event. Người vận hành có thể kết thúc phiên thử để bắt đầu lại khi một vòng chưa hoàn tất.

Bài kiểm lifecycle đọc lại điểm sau khi mở lại SQLite. Bài kiểm shell xác nhận nút chặn gửi trùng khi kịch bản đang chạy và hiển thị số liệu từ Engine.

## Tài liệu liên quan

- [08.02 — Onboarding và preflight](./02-onboarding.md)
- [08.02v — CLI gửi event vào Studio](./02v-studio-simulator-cli-round.md)
- [08.02w — Điều khiển phiên Simulator](./02w-simulator-session-controls.md)
- [ADR 0050 — Chạy vòng Simulator qua Engine worker](../../../docs/decisions/0050-studio-simulator-round-scenario.md)
