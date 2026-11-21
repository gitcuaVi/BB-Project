# 10.03 — OpenAI Realtime adapter

## Trạng thái

`[!]` Bị chặn (2026-11-21): cần OpenAI API key, chính sách gửi dữ liệu ra dịch vụ ngoài, và quyền chạy test với network thật. Chưa có trong môi trường phát triển hiện tại. 10.04 dùng provider port; adapter này cắm vào port đó khi được cấp quyền.

## Phạm vi

Kết nối server-side, gửi announcement text và nhận audio chunks.

## Công việc

- [ ] Cấu hình model/voice từ server config, không hard-code trong domain.
- [ ] WebSocket authentication chỉ trong trusted runtime.
- [ ] Tạo response với output audio format xác định.
- [ ] Decode `response.output_audio.delta` theo đúng thứ tự.
- [ ] Xử lý `response.output_audio.done`, `response.done` và error status.
- [ ] Timeout, cancel và reconnect session.
- [ ] Metrics latency, usage và error code.

## Nghiệm thu

- Audio bytes được lấy từ delta events, không từ completion event.
- Mất kết nối giữa job tạo trạng thái retryable/fallback xác định.
- Secret bị redact khỏi log.

## OpenAI Docs

<https://developers.openai.com/api/docs/guides/realtime-conversations>

## Tài liệu liên quan

- [Voice Runtime plan](../PLAN.md)
- [Audio queue](./04-audio-queue.md)
- [Fallback plan](./05-fallback.md)
