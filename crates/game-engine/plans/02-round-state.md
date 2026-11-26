# 03.02 — Round state machine

## Công việc

- [x] PREPARING → COUNTDOWN → ACCEPTING → SCORING.
- [x] SCORING → ANNOUNCING → SHOWING_RESULT.
- [x] Dùng monotonic deadlines.
- [x] Manual close/skip với command hợp lệ.
- [x] Voice done/timeout chuyển state đúng.

## Nghiệm thu

- Không nhận answer ngoài ACCEPTING.
- Deadline đóng vòng đúng một lần.
- Skip không cộng điểm.

## Phạm vi

Core round runtime nằm trong SessionEngine; RoundStore adapter/persistence và migration mới là consumer cần thiết. Buffer AnswerEvent chỉ memory/bounded, chưa nhận raw platform events hoặc durable ingestion (03.03). Voice chỉ job/status/ack/timeout, chưa gọi TTS/audio. Không tự resume vòng có buffer volatile sau restart; chỉ safe skip/abort, workflow continue đầy đủ thuộc 03.05.

Quyết định và policy pause/complete/abort, inclusive deadline, skip và restart: [ADR 0014](../../../docs/decisions/0014-round-runtime-monotonic.md).

## Transition table

| State hiện tại | Trigger hợp lệ | State tiếp theo / kết quả |
|---|---|---|
| idle / showing_result | Prepare | preparing, chọn câu enabled chưa dùng trong pinned package |
| preparing | Start | countdown, pin lịch mở/đóng theo monotonic clock |
| countdown | poll tại/sau countdown deadline | accepting_answers |
| accepting_answers | poll vượt answer deadline hoặc Close | scoring, ngừng nhận answer |
| scoring | poll | announcing, Domain chấm và commit settlement/leaderboard/voice job/audit nguyên tử |
| announcing | voice completed/failed/cancelled hoặc timeout | showing_result, giữ nguyên result |
| announcing | CancelVoice command (03.06) | showing_result, cancelled hoặc timed_out theo deadline, durable receipt; không đổi result/score |
| showing_result | ReplayVoice command (03.07), session active | announcing, job ID/deadline mới, durable receipt; giữ result/score/answer window |
| preparing / countdown / accepting_answers / scoring | Skip | idle, tiêu thụ câu/round number, không award/result |
| Vòng chưa chốt | AbortSession | idle và aborted, round stop/lifecycle/final snapshot cùng transaction |
| announcing | AbortSession | showing_result và aborted, cancel voice, giữ điểm đã commit |

Transition ngoài bảng bị từ chối; callback voice stale/đã xử lý và command retry là no-op hoặc trả receipt gốc. Pause/Complete chỉ tại idle/showing_result; Abort luôn được phép.

## Deadline, replay và recovery

Worker inject `RoundClock` gồm clock epoch và monotonic milliseconds; mỗi poll tối đa một transition. Countdown mặc định 3000 ms, voice timeout 15000 ms, cấu hình được validate. Poll trễ không kéo dài cửa sổ: deadline tính từ lịch ban đầu. Answer tại đúng accept_until vẫn hợp lệ; auto-close chỉ khi now > accept_until. Manual close không thay duration dùng tính speed bonus.

Chặn đổi epoch giữa vòng và clock chạy lùi, kể cả Prepare kế tiếp trong cùng epoch. Chỉ cho epoch mới sau khi vòng đã kết thúc. Buffer answer tối đa 10000, dedup theo platform/event ID, không nhận ngoài accepting_answers hoặc sai round/epoch/window. Participant registry tối đa 10000. Raw answer chỉ ở memory; checkpoint/audit không chứa raw text. Prepare tiêu thụ câu, Skip không tái sử dụng câu và không thêm applied round/result. Hết câu hoặc quá 500 vòng thì reject.

Round audit có sequence/checksum và causal lifecycle revision; lifecycle snapshot giữ round cursor. Replay đối chiếu projection/result/voice và journal, không bỏ event lỗi. Failed transaction giữ state/buffer để retry; restart vòng chưa hoàn tất trả recovery-required, không tự chấm từ buffer rỗng. Chỉ skip/abort an toàn; workflow continue thuộc 03.05.

03.05 bổ sung explicit RecoveryContinued: cùng round stop behavior với Abort ở bảng trên nhưng giữ session active. Vòng chưa chốt → idle skipped, announcing → showing_result/cancelled voice giữ điểm; không resume timer/buffer cũ. Xem [recovery transition table](./05-recovery.md).

## Overlay behavior

03.07: showing_result → announcing khi replay vẫn hiển thị cùng result và không mở timer đáp án. Voice job ID mới được phát một lần khi có playing delta; callback/status terminal của job cũ không dừng replay. Snapshot/reconnect không tự phát audio. Explicit replay có thể dùng epoch mới sau restart khi vòng đã kết thúc hoặc đã xử lý recovery; không tự resume audio cũ.

| RoundView | Nội dung được render |
|---|---|
| preparing | Câu hỏi, không answer/explanation hoặc timer |
| countdown | Câu hỏi và countdown deadline |
| accepting_answers | Câu hỏi, answer deadline và số answer buffered |
| scoring | Câu hỏi, ẩn timer và result chưa chốt |
| announcing / showing_result | Result đã commit, answer/explanation và voice job ID |
| idle / Skip | Không có round view |

UI chỉ render state và deadline do Engine quyết định. `RoundView` dùng QuestionView allowlist; tuyệt đối không gửi RoundCheckpoint nội bộ chứa đáp án ra frontend. Mapping GameSnapshot/transport thuộc Local API 05; không thay public schemas/generated types hay UI code trong 03.02.

## Kết quả nghiệm thu

13 test core vòng, gồm replay 200 seed, inclusive boundary, delayed poll, clock regression/epoch, commit failure/retry, manual close/skip, voice stale/late ack và restart. 16 test adapter kiểm atomic score/voice/audit, CAS/concurrent Prepare retry, migration up/down/failure, corruption/projection, privacy cascade và subprocess crash tại bốn phase trước commit cho scoring/abort. Cùng lifecycle tests hiện có: 25 test Engine, 89 test SQLite; 272 test Rust workspace đạt, fmt/Clippy all-targets/all-features `-D warnings` sạch.

Migration 5 được thêm mới; format settlement 02.03 và lifecycle v1 cũ giữ tương thích qua optional/default fields. Không thêm dependency ngoài hoặc đổi contract công khai. Tiếp theo: [03.03 Event ingestion](./03-event-ingestion.md).

## Tài liệu liên quan

- [Game Engine plan](../PLAN.md)
- [Session state](./01-session-state.md)
- [Scoring plan](../../domain/plans/03-scoring.md)
