# 10.04 — Audio queue

- [ ] VoiceJob state: queued/generating/ready/playing/completed/failed/cancelled.
- [ ] Bounded FIFO queue.
- [ ] Implement audio framing/metadata theo [voice playback v1](../../../contracts/events/voice-playback.v1.md). Contract prerequisite 00.05 đã có schema/fixture/SDK/OpenAPI; runtime v1 publish complete bounded PCM WAV trước playing, chưa implement queue/provider.
- [ ] Overlay acknowledgement playback started/completed.
- [ ] Dedup theo voice_job_id.
- [ ] Replay tạo job ID mới có liên kết job gốc.

## Nghiệm thu

- Hai kết quả liên tiếp không phát chồng nhau.
- Overlay reconnect không phát lại completed job.

## Tài liệu liên quan

- [Voice Runtime plan](../PLAN.md)
- [OpenAI Realtime adapter](./03-openai-realtime.md)
- [Overlay audio plan](../../../apps/overlay/plans/05-audio-effects.md)
