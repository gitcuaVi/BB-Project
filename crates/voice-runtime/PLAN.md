# Module plan: Voice Runtime

## Mục tiêu

Tạo một audio announcement cho mỗi kết quả vòng, phát vào OBS theo thứ tự và không bao giờ chặn Game Engine vô thời hạn.

## Work packages

1. [Announcement template](./plans/01-announcement-template.md)
2. [Username safety](./plans/02-username-safety.md)
3. [OpenAI Realtime adapter](./plans/03-openai-realtime.md)
4. [Audio queue](./plans/04-audio-queue.md)
5. [Fallback và circuit breaker](./plans/05-fallback.md)

## Trạng thái (2026-11-25)

10.01–10.02 và 10.05 hoàn tất, gồm Windows TTS offline và giới hạn một primary call còn sống. 10.04 còn replay; 10.03 chờ OpenAI key. Xem [ADR 0026](../../docs/decisions/0026-offline-windows-tts.md).

## Tiêu chí hoàn thành module

Contract prerequisite của 10.04 đã được tách và hoàn tất tại [00.05](../../contracts/plans/05-voice-playback.md): complete WAV/manifest, playback started/completed/failed ACK, OpenAPI và generated SDK. Đây chưa phải Voice queue/provider/playback implementation; các work packages 10.01–10.05 vẫn theo thứ tự hiện có.

- Một `voice_job_id` chỉ phát tối đa một lần.
- API key không đi vào overlay/browser.
- Audio lỗi/timeout vẫn cho phép vòng tiếp tục.
- Có disclosure giọng AI.

## Tài liệu liên quan

- [Game Engine plan](../game-engine/PLAN.md)
- [Overlay audio plan](../../apps/overlay/plans/05-audio-effects.md)
- [Functional flows](../../docs/architecture/FUNCTIONAL_FLOWS.md)
- [Troubleshooting map](../../docs/operations/TROUBLESHOOTING_MAP.md)
