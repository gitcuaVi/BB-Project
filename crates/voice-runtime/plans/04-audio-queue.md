# 10.04 — Audio queue

- [ ] VoiceJob state: queued/generating/ready/playing/completed/failed/cancelled.
- [ ] Bounded FIFO queue.
- [ ] Chunk framing và format metadata. Cần contract mới trong `contracts/` (audio stream + acknowledgement started/completed); Overlay 07.05 đang chờ contract này.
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
