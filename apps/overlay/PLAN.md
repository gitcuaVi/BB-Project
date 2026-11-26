# Module plan: OBS Overlay

## Mục tiêu

Render giao diện 9:16 trong OBS Browser Source, đồng bộ hoàn toàn từ Game Engine.

## Work packages

1. [Khung giao diện](./plans/01-layout.md)
2. [State sync](./plans/02-state-sync.md)
3. [Question và timer](./plans/03-question-timer.md)
4. [Chat và leaderboard](./plans/04-chat-leaderboard.md)
5. [Audio và effects](./plans/05-audio-effects.md)

## Tiêu chí hoàn thành module

- Chạy 1080×1920 và 720×1280.
- Reconnect không mất state.
- Không render raw HTML từ platform.
- Smoke test Browser Source 1080×1920 với hình và tín hiệu audio trong OBS đã đạt. [15.02b](../../tests/plans/03-obs-browser-source.md)
- Chạy ổn định 4 giờ trong OBS còn chờ nghiệm thu với [harness 15.03a](../../tests/plans/04-obs-soak.md).

## Tài liệu liên quan

- [TypeScript standards](../../docs/standards/TYPESCRIPT.md)
- [Local API plan](../../crates/local-api/PLAN.md)
- [Functional flows](../../docs/architecture/FUNCTIONAL_FLOWS.md)
- [Hướng dẫn đọc code](../../docs/operations/READING_GUIDE.md)
