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

- 10.01–10.02 hoàn tất: template và tên đọc an toàn.
- 10.03 bị chặn: chưa có OpenAI key/quyền chạy integration thật.
- 10.04 hoàn tất queue/Engine/Local API, gồm replay durable 03.07: ID/root do Engine cấp, không phụ thuộc volatile history; ACK stale không kết thúc job mới. 420 Rust workspace test và 128 Overlay test pass.
- 10.05 hoàn tất adapter Windows TTS, clip fallback, deadline, circuit breaker và giới hạn một primary call còn sống sau timeout/reset. Studio 08 sẽ sở hữu composition/settings. Audio thật trong OBS và chất lượng giọng tiếng Việt vẫn cần nghiệm thu trên máy có installed voice phù hợp.
- Composition Studio hoàn tất (2026-12-21): Studio dò giọng Windows đã cài khi khởi động (`WindowsTts::detect`). Có giọng `vi-VN` thì dùng làm provider chính để đọc người thắng, preflight báo "có giọng đọc"; không có thì giữ chime và preflight cảnh báo "âm thanh dự phòng". Không tự đọc tiếng Việt bằng giọng en-US. `LQS_TTS_VOICE=<tên giọng>` chọn một giọng đã cài khác, `off` chỉ dùng clip. Lỗi dò hoặc tổng hợp luôn rơi về clip, vòng không bị chặn. Máy dev hiện chỉ có giọng en-US nên chất lượng tiếng Việt chưa nghiệm thu: xem [checklist nghiệm thu](../../docs/operations/ACCEPTANCE_OBS_VOICE.md), phần A. Từ 2026-12-28 Studio nhận cả giọng OneCore cài từ Windows Settings ([ADR 0062](../../docs/decisions/0062-onecore-voices.md)).
- 05.05 hoàn tất emergency mute toàn runtime/Overlay qua endpoint control riêng: queue dừng trước callback Engine, bỏ provider/ACK muộn, unmute không tự resume. 427 Rust workspace và 131 Overlay tests pass; xem [mute plan](../local-api/plans/05-emergency-voice-mute.md).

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
