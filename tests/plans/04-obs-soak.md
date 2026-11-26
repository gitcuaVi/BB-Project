# 15.03a — Soak OBS Browser Source

- [x] Harness giữ cùng OBS portable, Browser Source và Local API trong suốt lượt chạy.
- [x] Theo chu kỳ chạy một phiên mới, kiểm khung hình và tín hiệu audio trên mixer, xác nhận ACK trong SQLite.
- [x] Ghi tiến độ, RAM của tiến trình OBS và số khung hình OBS bỏ qua. Lượt cuối bắt đầu sau thời lượng yêu cầu.
- [ ] Nghiệm thu với lượt chạy đủ bốn giờ.

Build Overlay production trước khi chạy. Trên Windows desktop, lệnh mặc định chạy tối thiểu 14.400 giây với một lần kiểm mỗi 60 giây.

```powershell
$env:LQS_TEST_OBS_ROOT = 'C:/Program Files/obs-studio'
cargo test -p live-quiz-local-api --test obs_voice obs_browser_source_soak --locked -- --ignored --nocapture
```

Đặt `LQS_TEST_OBS_SOAK_SECONDS` và `LQS_TEST_OBS_SOAK_INTERVAL_SECONDS` để chạy kiểm tra ngắn. Mỗi dòng `OBS soak probe=` xác nhận một phiên đã hoàn tất. Kết quả bốn giờ cần dòng `OBS soak complete` ghi ít nhất 14.400 giây và kết quả test đạt. Thống kê RAM và khung hình là dữ liệu quan sát, tách khỏi điều kiện kiểm hình, mixer và ACK.

## Tài liệu liên quan

- [Kiểm thử hệ thống](../PLAN.md)
- [Smoke test OBS](./03-obs-browser-source.md)
