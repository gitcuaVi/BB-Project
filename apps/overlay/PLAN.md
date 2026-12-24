# Module plan: OBS Overlay

## Mục tiêu

Render giao diện 9:16 trong OBS Browser Source, đồng bộ hoàn toàn từ Game Engine.

## Work packages

1. [Khung giao diện](./plans/01-layout.md)
2. [State sync](./plans/02-state-sync.md)
3. [Question và timer](./plans/03-question-timer.md)
4. [Chat và leaderboard](./plans/04-chat-leaderboard.md)
5. [Audio và effects](./plans/05-audio-effects.md)
6. [Giao diện Overlay](./plans/06-visual-design.md)

## Tiêu chí hoàn thành module

- Chạy 1080×1920 và 720×1280 trên OBS Browser Source. [15.02b](../../tests/plans/03-obs-browser-source.md)
- Reconnect giữ state cuối và bắt kịp cập nhật bị lỡ. Đã kiểm trên Chromium với Local API thật. [07.02](./plans/02-state-sync.md)
- Không render raw HTML từ platform.
- Smoke test với hình, tín hiệu audio và ACK cho clip đầu lẫn replay đã đạt ở cả hai độ phân giải. [15.02b](../../tests/plans/03-obs-browser-source.md)
- Soak OBS 4 giờ đạt 241 lần kiểm hình, tín hiệu mixer và ACK. [15.03a](../../tests/plans/04-obs-soak.md)

## Tài liệu liên quan

- [TypeScript standards](../../docs/standards/TYPESCRIPT.md)
- [Local API plan](../../crates/local-api/PLAN.md)
- [Functional flows](../../docs/architecture/FUNCTIONAL_FLOWS.md)
- [Hướng dẫn đọc code](../../docs/operations/READING_GUIDE.md)
