# 15.02a — Overlay và voice qua trình duyệt

- [x] Chạy bundle Overlay production từ Local API thật với SQLite tạm và clip fallback offline.
- [x] Kiểm Overlay nhận câu hỏi qua WebSocket, phát WAV trong Chromium và gửi ACK để Engine chốt voice trước timeout.
- [x] Lặp lại bằng replay với job ID mới. Kiểm kết quả sau khi tải lại trang.

Chromium headless kiểm luồng trình duyệt với autoplay được bật như môi trường Browser Source. Nghiệm thu thiết bị âm thanh và soak bốn giờ trong OBS thuộc tiêu chí riêng.

Bài test chạy trong workflow Overlay sau khi build frontend. Để chạy tại máy phát triển, build bằng `npm run build` trong `apps/overlay`, đặt `LQS_TEST_CHROMIUM` thành đường dẫn executable Chrome hoặc Chromium, rồi chạy từ repo root.

```text
cargo test -p live-quiz-local-api --test browser_voice --locked -- --ignored
```

Bài test dùng hồ sơ trình duyệt tạm và CDP loopback để kiểm giao diện. Token Overlay chỉ truyền khi điều hướng trang. Đồng hồ Engine dừng trước deadline voice để trạng thái `completed` trong SQLite chứng minh ACK đến từ Overlay thật.

## Tài liệu liên quan

- [System testing plan](../PLAN.md)
- [Overlay audio](../../apps/overlay/plans/05-audio-effects.md)
