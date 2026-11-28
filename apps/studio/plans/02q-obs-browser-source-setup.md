# 08.02q — Thiết lập OBS Browser Source từ Studio

- [x] Tạo URL loopback với credential overlay riêng, dùng lại URL khi sao chép trong cùng lượt chạy.
- [x] Sao chép bằng clipboard Windows từ native host và hướng dẫn cấu hình Browser Source 1080 × 1920.
- [x] Kiểm quyền overlay, URL sau restart và phản hồi giao diện.

Work package này hỗ trợ thiết lập thủ công. Phát hiện kết nối OBS và kiểm audio thực tế thuộc phần chẩn đoán tiếp theo.

Trong Studio, bấm **Sao chép URL cho OBS** rồi dán vào URL của Browser Source với `Local file` tắt. Đặt 1080 × 1920 và bật `Control audio via OBS` nếu muốn đưa âm thanh vào mixer OBS. Thay URL trong OBS sau khi Studio khởi động lại.

Test runtime dùng Local API thật để kiểm URL loopback, quyền overlay, cấm gọi control và vô hiệu token cũ sau restart. Test giao diện mô phỏng IPC để kiểm thông báo sao chép và thử lại khi clipboard bận.

## Tài liệu liên quan

- [08.02 — Onboarding và preflight](./02-onboarding.md)
- [OBS Integration](../../../crates/obs-integration/PLAN.md)
- [15.02b — Audio qua OBS Browser Source](../../../tests/plans/03-obs-browser-source.md)
- [ADR 0044 — URL OBS Browser Source theo lượt chạy](../../../docs/decisions/0044-studio-obs-browser-source-url.md)
- [OBS Browser Source](https://obsproject.com/kb/browser-source)
- [Điều khiển audio Browser Source trong OBS](https://obsproject.com/blog/progress-report-september-2019)
