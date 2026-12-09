# 08.03c — Participants, correct count và leaderboard

- [x] Engine worker trả số participants, số người đã có câu đúng và top 10 leaderboard cùng trạng thái vòng.
- [x] Panel điều khiển vòng hiển thị các số liệu này, làm mới theo cùng chu kỳ đọc trạng thái.
- [x] Kiểm vòng Simulator có chấm điểm và dữ liệu hiển thị không bị diễn giải như HTML.

Dữ liệu lấy từ `Leaderboard::top` của domain nên thứ tự và tie-break không bị tính lại ở Studio. Studio chỉ đọc và render; không có đường ghi. Tên hiển thị do người xem chat cung cấp nên panel gán bằng `textContent`. Payload được kiểm kiểu ở shell trước khi render; payload sai làm panel báo không đọc được trạng thái thay vì hiển thị dữ liệu dở dang.

## Tài liệu liên quan

- [08.03 — Live control](./03-live-control.md)
- [08.03b — Điều khiển vòng từ Studio](./03b-round-controls.md)
- [01.04 — Leaderboard](../../../crates/domain/PLAN.md)
