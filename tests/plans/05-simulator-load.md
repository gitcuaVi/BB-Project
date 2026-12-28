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

### Đo lại ngày 2026-12-28

Lượt đầu, lúc máy phát triển đang bận, bài 100 event/giây hỏng: một lô 100 comment không xong trong một giây, mới nhận 392 comment. Chạy riêng thì đạt: 6.000 comment, comment cuối ở 59,18 giây, P95 2,47 ms. Burst đạt ở 1,62 giây.

Bài 10.000 người chơi đạt ở mọi lượt nhưng mất 43–79 giây, so với 35,69 giây ngày 2026-11-26. Để tách máy khỏi code, bản `72afabc` (bản của bảng trên) và bản `011367f` được chạy cùng lúc trên cùng máy, hai lượt:

| Bản | Lượt 1 | Lượt 2 |
|---|---:|---:|
| `72afabc` | 44,86 giây | 42,72 giây |
| `011367f` | 44,33 giây | 43,32 giây |

Hai bản ngang nhau, nên chênh lệch đến từ máy, không phải code. Khi một bài tải hỏng, chạy lại riêng bài đó lúc máy rảnh; nếu vẫn chậm thì so hai bản cùng lúc như trên trước khi kết luận.

## Tài liệu liên quan

- [Kiểm thử hệ thống](../PLAN.md)
- [Simulator](../../tools/event-simulator/PLAN.md)
- [Testing standards](../../docs/standards/TESTING.md)
