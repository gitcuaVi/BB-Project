# 15.02c — Simulator → Engine → Overlay

- [x] Chạy CLI Simulator với kịch bản một đáp án đúng qua Local API thật.
- [x] Kiểm tên người chơi và điểm hiển thị trong Overlay production trên Chromium, gồm tải lại trang.
- [x] Cấu hình workflow Overlay để chạy cùng bài kiểm ACK audio.

Build Overlay production và Simulator trước khi chạy. Đặt `LQS_TEST_CHROMIUM` và `LQS_TEST_SIMULATOR` thành đường dẫn executable. Truyền token control cho process con qua môi trường. Dùng kịch bản synthetic chỉ có một người chơi để kết quả xác định được.

```powershell
cargo build -p live-quiz-event-simulator --locked
cargo test -p live-quiz-local-api --test browser_voice --locked -- --ignored
```

Lượt chạy trên Windows ngày 2026-11-26 đạt với Chrome headless, Local API và SQLite thật. Tên người thắng và điểm vẫn hiển thị sau khi tải lại trang. SQLite ghi nhận `completed` cho voice gốc và replay trước deadline.

## Tài liệu liên quan

- [Kiểm thử hệ thống](../PLAN.md)
- [Bài kiểm Overlay và voice](./02-browser-voice.md)
- [Simulator](../../tools/event-simulator/PLAN.md)
