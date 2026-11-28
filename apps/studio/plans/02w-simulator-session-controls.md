# 08.02w — Điều khiển phiên Simulator từ Studio

- [x] Hiển thị trạng thái phiên và gói đang chọn trong chế độ Simulator.
- [x] Bắt đầu hoặc kết thúc phiên thử bằng command của Engine worker.
- [x] Kiểm thao tác lặp, phiên đã phục hồi và việc giới hạn điều khiển theo hồ sơ Simulator.

Điều khiển này phục vụ phiên thử. Chuẩn bị vòng, chạy kịch bản từ giao diện và điều khiển phiên live có phạm vi riêng.

Mở Studio với `--simulator`, chọn gói đã tải trong hồ sơ thử rồi bấm **Bắt đầu phiên thử**. **Kết thúc phiên thử** yêu cầu xác nhận và gửi ID của phiên đang hiển thị. Sau restart, Studio đọc lại phiên đang mở để người vận hành tiếp tục hoặc kết thúc.

Bài kiểm lifecycle dùng Engine và SQLite thật để kiểm preflight, thao tác lặp, phiên phục hồi và lệnh kết thúc mang ID cũ. Test giao diện kiểm panel ẩn trong hồ sơ live, trạng thái sau khi bắt đầu và phản hồi khi người dùng hủy xác nhận kết thúc.

## Tài liệu liên quan

- [08.02 — Onboarding và preflight](./02-onboarding.md)
- [08.02u — Hồ sơ Simulator](./02u-isolated-simulator-mode.md)
- [08.02v — CLI gửi event vào Studio](./02v-studio-simulator-cli-round.md)
- [ADR 0049 — Điều khiển phiên thử bằng native command](../../../docs/decisions/0049-studio-simulator-session-control.md)
