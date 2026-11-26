# 0028 — Durable voice replay với job identity do Engine cấp

## Context

Contract đã có `replay_voice`, queue đã replay được announcement trong memory, nhưng Engine gắn voice job ID bằng round ID. ACK của lần phát cũ có thể bị hiểu nhầm nếu tái dùng ID; replay phải có receipt và timeout độc lập mà không chấm lại vòng.

## Decision

- `RoundCommand::ReplayVoice` chỉ hợp lệ khi session active và vòng hiện tại showing_result. Engine chuyển showing_result → announcing với `VoiceReplayed`, giữ result/leaderboard/answer window/closed_at, đặt status queued và deadline mới.
- Job đầu vẫn dùng round ID. Replay dùng command ID làm job ID; registry command toàn cục ngăn va chạm với Prepare hoặc replay trước. Không nối suffix nên ID vẫn trong giới hạn 256 ký tự. Mọi command retry cùng fingerprint trả receipt, không thêm job/transition.
- Checkpoint thêm optional `replay_voice_job_id`. None giữ nghĩa legacy round ID và không serialize field, để journal/runtime snapshot v1 cũ vẫn round-trip cùng nội dung/checksum. Chỉ VoiceReplayed được đổi identity/deadline; callback phải khớp current job ID.
- Replay từ showing_result có thể rebase epoch sang worker mới, đặt monotonic observation bằng clock mới. Replay trong cùng epoch vẫn cấm clock lùi. Vòng announcing sau restart phải qua explicit recovery trước; không resume answer window/audio cũ.
- Bảng `voice_jobs` hiện có đã hỗ trợ nhiều job mỗi round; audit event_type là chuỗi mở. Thêm row queued mới cùng transaction với round/audit/runtime snapshot, không migration/dependency/public contract mới. Projection round cập nhật epoch khi explicit replay rebase.
- Recovery đối chiếu toàn bộ voice rows trong session với causal round journal, gồm status/round identity/count của job trước; không để job hiện tại che corruption của job gốc.
- Queue nhận `VoiceJobRequest` với ID và replay_of root do Engine cấp, không cần volatile replay history. Local API dựng announcement lại từ RoundResult đã commit và phục vụ manifest có round ID gốc/job ID mới.
- Local API yêu cầu provider cho replay mới. Receipt cũ vẫn đọc được khi không provider; queue/worker không enqueue lại audio khi `round_view` còn recovery-required. Cancel chỉ dừng queue sau Engine commit mới, ACK stale không kết thúc job mới.
- Overlay tiếp tục render result, chỉ phát ID mới khi thấy playing delta; snapshot/reconnect không phát lại. Schema/SDK hiện tại biểu diễn đủ hành vi nên không đổi contract.

## Alternatives

- Queue tự cấp `{round}#replayN`: phụ thuộc lịch sử volatile, có thể mất counter sau restart hoặc vượt độ dài ID. Chỉ giữ helper queue cũ cho consumer thuần memory; không dùng làm identity cho integration.
- Giữ showing_result và cho UI tự chạy audio: mất owner deadline/state và bypass recovery của Engine. Không chọn.
- Dùng lại artifact/job ID gốc: ACK stale và dedup consumer không phân biệt hai lần phát. Không chọn.

## Consequences

- Nội dung và điểm giữ nguyên; replay vẫn có thể timeout/fail/cancel và phiên tiếp tục. Provider gọi ngoài Engine worker như trước.
- Restart trong replay tạo recovery-required; operator continue hủy current replay, sau đó có thể explicit replay bằng ID mới/clock mới.
- Journal v1 cũ vẫn đọc được. Runtime cũ không hiểu VoiceReplayed/field mới; không hỗ trợ downgrade đọc session đã ghi replay.
- Nghiệm thu browser/OBS thực tế vẫn riêng; test tự động kiểm core, atomic rollback/reopen/restore, HTTP manifest/ACK/restart, schema-valid WebSocket và Overlay rendering/playback decisions.

## Status

Accepted (2026-11-25, work package 03.07; khép replay 05.03/10.04b).

## Tài liệu liên quan

- [03.07 — Voice replay](../../crates/game-engine/plans/07-voice-replay.md)
- [ADR 0027 — Durable cancel](./0027-durable-voice-cancel-command.md)
- [Recovery](../../crates/game-engine/plans/05-recovery.md)
- [Voice playback contract](../../contracts/events/voice-playback.v1.md)
