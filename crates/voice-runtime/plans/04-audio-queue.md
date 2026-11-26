# 10.04 — Audio queue

## 10.04a — Queue core (hoàn tất 2026-11-21)

- [x] VoiceJob state: queued/generating/ready/playing/completed/failed/cancelled.
- [x] Bounded FIFO queue.
- [x] Implement audio framing/metadata theo [voice playback v1](../../../contracts/events/voice-playback.v1.md).
- [x] Overlay acknowledgement playback started/completed, ở mức state machine.
- [x] Dedup theo voice_job_id.
- [x] Replay tạo job ID mới có liên kết job gốc.

### Kết quả

`VoiceQueue` (`src/queue.rs`) là pure state machine: không thread, timer hay network. Owner (Engine worker) gọi theo thứ tự; Engine deadline là authoritative.

**Trạng thái và thứ tự**

- Luồng state: queued → generating → ready → playing → completed | failed | cancelled | timed_out.
- Strict FIFO: một job generating và một job playing tại một thời điểm; chỉ job đầu hàng được phát. Hàng đợi tối đa 8 job chưa kết thúc, đầy trả `Full`.
- `ready` hiển thị là `generating` trong contract game-view, vì contract không có state ready.

**Dedup và artifact**

- Dedup theo ID cho cả job đang chạy và 256 ID đã kết thúc (tombstone → Local API trả 410).
- Artifact bị bỏ khi job kết thúc. `artifact(id)` trả Ready, NotReady, Gone hoặc Unknown, map thẳng sang các port của Local API.

**ACK**

- Chỉ áp cho job đang phát và đúng ID. `Started` một lần.
- `Completed` trước `Started` bị bỏ qua (reordered). `Failed` được phép trước `Started` (autoplay, decode).
- Timeout/cancel thắng ACK đến muộn.

**Replay**

Helper thuần memory `replay` tạo `{root}#replay{n}` từ 32 job gần nhất. Integration 03.07 dùng `enqueue_job(VoiceJobRequest)` với job ID bằng command ID do Engine cấp và `replay_of = root round ID`; có thể tạo lại announcement từ committed result sau mất volatile history. Không dùng lại artifact ID.

**WAV**

`encode_wav` tạo WAV PCM s16le mono 24 kHz với header 44 byte canonical, 1–720000 sample. 10 ms im lặng khớp từng byte với golden `short.wav` của contract.

### Validation

6 test mới: FIFO không phát chồng; ACK stale/lặp/reordered/sau timeout; lỗi tạo audio và failed trước started; dedup và capacity; replay; WAV golden và giới hạn. Voice Runtime có 13 test, workspace 392 test đạt.

## 10.04b — Nối Engine và Local API (hoàn tất, gồm replay 03.07 ngày 2026-11-25)

- [x] Engine worker tạo job khi vòng vào `announcing` (announcement từ `RoundResult`), chạy provider ngoài worker thread, publish `voice.current_job`.
- [x] Implement `VoiceArtifactSource`/`PlaybackAckSink` của Local API từ `VoiceQueue`; ACK completed/failed gọi `finish_round_voice`.
- [x] `cancel_voice`: announcing → showing_result; từ 03.06 đi qua durable `RoundCommand::CancelVoice`, queue chỉ cancel sau Engine commit mới.
- [x] `replay_voice`: Engine ReplayVoice/VoiceReplayed có durable receipt, chuyển showing_result → announcing với job/deadline mới và giữ result/score. Queue nhận ID/root do Engine cấp; manifest/ACK tách round/job identity. Retry/restart không tạo thêm job; thiếu provider chỉ chặn command mới.
- [x] Provider offline: Windows TTS + fallback clip 10.05 đã có (2026-11-25), embedding app cắm qua `SpeechSynthesizer`. OpenAI 10.03 vẫn bị chặn; composition/settings Studio và nghiệm thu OBS thật chưa xong.

### Kết quả 10.04b

**Bật voice**

`CommandRuntime::spawn_with_voice(..., Arc<dyn SpeechSynthesizer>)` bật voice; `runtime.voice_playback(auth)` trả `VoicePlayback` cho `RuntimeServices.voice`. `spawn` thường giữ voice tắt như trước (route `/voice/*` 503, Engine timeout).

**Luồng trong worker**

- Sau mỗi command, poll hoặc ingest, worker so state vòng của Engine với queue:
  - Vòng đang `announcing` và có result → enqueue current voice_job_id với `announce(result)`; job đầu dùng round ID, replay dùng command ID và giữ root round ID.
  - Job còn mở nhưng Engine đã rời announcing (timeout/cancel/abort) → `time_out`.
- Provider chạy trên thread `voice-provider` và trả WAV về worker qua cùng bounded request queue. Worker không bao giờ chờ provider.
- `voice` entity của view lấy từ queue:
  - `is_ai_voice_enabled` theo provider.
  - `current_job` là job mở đầu hàng hoặc job vừa kết thúc, để Overlay thấy status terminal và dừng phát.

**ACK và artifact**

- ACK qua `PlaybackAckSink` được `try_send` vào worker; queue đầy → 503 để Overlay retry.
- ACK completed/failed của job đang phát → `finish_round_voice(Completed|Failed)`: Engine sang showing_result sớm hơn timeout. Timeout vẫn là authoritative.
- Artifact được dựng thành `ReadyVoiceArtifact` (kiểm lại header/hash) ngay lúc lookup.
- Chưa kiểm playback owner theo client: mọi overlay token hợp lệ đều được lấy artifact.

**Hạn chế đã biết**

Hạn chế durable receipt của `cancel_voice` đã được sửa ở [03.06](../../game-engine/plans/06-durable-voice-cancel.md) (2026-11-25): retry sau restart trả duplicate từ round journal, không tạo transition hoặc cancel voice của vòng kế tiếp.

**Validation**

Test `tests/voice_runtime.rs` dùng Engine + SQLite thật và provider im lặng:

- Manifest/WAV 200, đúng 524 byte.
- ACK started/completed → manifest 410 (Engine đã kết thúc voice) mà không cần tiến clock 15 giây.
- `cancel_voice` → showing_result và 410; ACK muộn 204 nhưng không đổi gì; cancel lần hai bằng ID mới bị `invalid_transition`; replay được accepted, cancel replay rồi complete session được.

Workspace 393 test đạt.

## Bổ sung backpressure provider (2026-11-25)

- Channel worker → provider đổi từ unbounded sang bounded, tối đa 8 request; gửi bằng `try_send`, không chặn Engine worker.
- Channel đầy hoặc provider ngắt kết nối: job chuyển failed; worker gọi `finish_round_voice(Failed)` để Engine rời announcing ngay, không chờ voice timeout. Notification được thử lại nếu store lỗi.
- Provider bỏ qua request đã bị cancel/timeout trước lúc bắt đầu tổng hợp. Audio đang tổng hợp vẫn có thể hoàn tất muộn; queue tiếp tục từ chối kết quả stale như trước.
- Regression test với provider treo tái hiện backlog không giới hạn trước sửa; sau sửa có failed khi đầy và chỉ tổng hợp job đầu tiên, bỏ các job đã hủy.
- Integration test qua Local API + SQLite thật chạy 10 session liên tiếp khi provider treo: command vẫn phản hồi; session cuối hoàn tất bằng failed do backpressure mà không tiến clock tới voice deadline.
- Nghiệm thu sau bổ sung durable cancel 03.06: 411 test Rust workspace pass, fmt/Clippy sạch (2026-11-25).
- 03.07 hoàn tất replay: tổng 420 Rust test và 128 Overlay test pass. Có rollback 4 điểm, reopen/restore/explicit recovery, callback stale, manifest đúng root/job, receipt không provider, clock epoch mới, schema-valid WebSocket và rendering/playback regressions. Xem [03.07](../../game-engine/plans/07-voice-replay.md).

## Nghiệm thu

05.05 emergency mute do Engine worker sở hữu: cancel toàn bộ open queue job/artifact, không gửi synthesis request mới và kết thúc announcing bằng callback Cancelled. Provider response/ACK muộn bị bỏ; unmute không phục hồi audio cũ. Store lỗi vẫn giữ queue dừng và worker thử callback lại ở poll. Xem [mute plan](../../local-api/plans/05-emergency-voice-mute.md).

- Hai kết quả liên tiếp không phát chồng nhau: có test ở queue (10.04a). Bridge Engine/Local API đã được kiểm ở 10.04b; nghiệm thu phát thật trong OBS vẫn chưa xong.
- Overlay reconnect không phát lại completed job: Overlay 07.05 chỉ phát job chuyển `playing` qua delta; queue không phát lại job đã kết thúc.

## Tài liệu liên quan

- [Voice Runtime plan](../PLAN.md)
- [OpenAI Realtime adapter](./03-openai-realtime.md)
- [Overlay audio plan](../../../apps/overlay/plans/05-audio-effects.md)
