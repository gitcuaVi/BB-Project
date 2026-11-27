# 15.03a — Soak OBS Browser Source

- [x] Harness giữ cùng OBS portable, Browser Source và Local API trong suốt lượt chạy.
- [x] Theo chu kỳ chạy một phiên mới, kiểm khung hình và tín hiệu audio trên mixer, xác nhận ACK trong SQLite.
- [x] Ghi tiến độ, RAM của tiến trình OBS và số khung hình OBS bỏ qua. Lượt cuối bắt đầu sau thời lượng yêu cầu.
- [x] Nghiệm thu với lượt chạy đủ bốn giờ.

Build Overlay production trước khi chạy. Trên Windows desktop, lệnh mặc định chạy tối thiểu 14.400 giây với một lần kiểm mỗi 60 giây.

```powershell
$env:LQS_TEST_OBS_ROOT = 'C:/Program Files/obs-studio'
cargo test -p live-quiz-local-api --test obs_voice obs_browser_source_soak --locked -- --ignored --nocapture
```

Đặt `LQS_TEST_OBS_SOAK_SECONDS` và `LQS_TEST_OBS_SOAK_INTERVAL_SECONDS` để chạy kiểm tra ngắn. Mỗi dòng `OBS soak probe=` xác nhận một phiên đã hoàn tất. Kết quả bốn giờ cần dòng `OBS soak complete` ghi ít nhất 14.400 giây và kết quả test đạt. Thống kê RAM và khung hình là dữ liệu quan sát, tách khỏi điều kiện kiểm hình, mixer và ACK.

Lượt 4 giờ đầu tiên ngày 2026-11-26 đạt 21 lần kiểm và dừng ở phút 21 vì thiếu tín hiệu mixer hoặc ACK. Harness hiện đọc SQLite theo chu kỳ độc lập với WebSocket, in riêng trạng thái SQLite và việc nhận peak khi hết hạn, đồng thời giữ bản sao bundle production trong thư mục tạm của lượt chạy. Smoke test và lượt tăng tốc đạt 180 phiên trong 181 giây, tổng số khung hình OBS bỏ qua bằng 0.

Lượt nghiệm thu từ tối 26/11 đến sáng 27/11/2026 (UTC+7) đạt 14.400 giây với OBS Studio 31.1.2 và Browser Source 1080×1920. Cả 241 lần kiểm hình, mixer và ACK đều đạt. OBS ghi nhận tổng cộng 5 khung hình bỏ qua và dùng 94,32 MB RAM ở lần kiểm cuối. Log kết thúc bằng `OBS soak complete elapsed_s=14400 probes=241` và `test result: ok`.

## Tài liệu liên quan

- [Kiểm thử hệ thống](../PLAN.md)
- [Smoke test OBS](./03-obs-browser-source.md)
