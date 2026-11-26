# 15.03b — Tải Simulator qua Local API

- [x] 6.000 event trong 60 giây, 100 kết quả mỗi giây.
- [x] 1.000 comment có kết quả trong vòng hai giây.
- [x] 10.000 ID người chơi khác nhau trong một phiên.

Chạy riêng trên Windows hoặc Linux để đo thời gian thực qua loopback, Local API, Engine và SQLite. Dùng clock nghiệp vụ của harness để tách thời hạn vòng chơi khỏi thời gian đo tải. Đo theo đồng hồ monotonic, từ lúc gửi HTTP đến lúc nhận kết quả ingress.

```powershell
cargo test -p live-quiz-event-simulator --test end_to_end --release --locked -- --ignored --test-threads=1 --nocapture
```

Mỗi kịch bản kiểm số lượng được chấp nhận và kết quả phiên. Báo cáo P95 của HTTP loopback gồm chi phí client/server và là giới hạn trên của phần xử lý ingress trên cùng request. Chạy trên máy mục tiêu để đối chiếu ngân sách xử lý comment 50 ms.

Kịch bản 10.000 người dùng dùng cửa sổ chạy 120 giây để phát hiện chi phí tăng theo quy mô phiên. Rà soát đường nóng của Engine và Local API để tránh dựng snapshot bền vững chỉ để kiểm dung lượng, poll timer chưa đến hạn hoặc dựng trạng thái hiển thị. Dùng chỉ mục định danh trong bộ nhớ cho so sánh bảng xếp hạng khi chốt phiên và kiểm journal/recovery. Giữ nguyên bộ đếm, thứ tự xếp hạng, transition và dữ liệu recovery. Đối chiếu qua test round/recovery và các bài state sync hiện có.

Kết quả release trên Windows ngày 2026-11-26. Bài thông lượng gửi từng lô 100 comment ở đầu mỗi giây, kiểm thời hạn từng lô và chạy đủ 60 giây.

| Kịch bản | Comment được nhận | Thời điểm nhận comment cuối | P95 HTTP | Thời gian chốt phiên |
|---|---:|---:|---:|---:|
| Burst | 1.000 | 1,47 giây | 1,90 ms | 0,11 giây |
| 10.000 người chơi | 10.000 | 35,69 giây | 5,84 ms | 3,23 giây |
| 100 event/giây | 6.000 | 59,20 giây | 2,42 ms | 0,11 giây |

## Tài liệu liên quan

- [Kiểm thử hệ thống](../PLAN.md)
- [Simulator](../../tools/event-simulator/PLAN.md)
- [Testing standards](../../docs/standards/TESTING.md)
