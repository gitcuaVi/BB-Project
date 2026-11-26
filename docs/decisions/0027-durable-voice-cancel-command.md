# 0027 — Durable voice cancellation trong round journal

## Context

Local API 10.04b gọi `finish_round_voice(Cancelled)` cho `cancel_voice`. Callback không có command ID, nên cache process dedup được nhưng restart làm mất receipt. Command retry bị invalid_transition dù cancellation đã commit.

## Decision

- Bổ sung `RoundCommand::CancelVoice` vào Engine và dùng đường `execute_round_checked`/round journal hiện có.
- Engine vẫn là owner announcing → showing_result. Result, leaderboard và voice deadline không đổi. Cancel tại deadline giữ semantics callback hiện có: sau deadline là timed_out, tại deadline vẫn cancelled; poll timeout vẫn có thể thắng nếu đã chạy trước.
- `VoiceFinished` có `RoundCause::Command`, chứa command ID, session/round target và expected RoundState trong fingerprint. Event validator kiểm status theo monotonic deadline và bảo toàn checkpoint như các transition khác.
- SQLite đã ghi voice status, round audit/receipt, projection và runtime snapshot trong cùng transaction; tái sử dụng đầy đủ, không thêm dependency/migration/public contract.
- Local API chỉ cancel queue sau commit mới. Receipt replay không mutate queue hoặc vòng hiện tại; không cần provider/audio artifact sau restart.
- Retry trả effect gốc/duplicate, thời điểm xử lý dùng convention của round command tại ADR 0023. ID thay target/guard là conflict. Rejected-result cache vẫn thuộc process hiện tại.

## Alternatives

- Ghi receipt riêng ở Local API: tạo nguồn authoritative thứ hai và cần transaction cross-module. Không chọn.
- Gắn command ID vào callback ACK: trộn command người điều khiển với sự kiện playback, thay đổi semantics callback. Không chọn.

## Consequences

- Cancellation mới có durable receipt cùng retention của session; cancellation từ phiên bản cũ không có command ID nên không được backfill.
- Journal v1 cũ tiếp tục đọc được. Runtime cũ không hiểu variant command mới; không hỗ trợ downgrade đọc journal đã ghi bởi 03.06.
- Overlay tiếp tục render status terminal và dừng audio. Replay voice vẫn bị chặn; gói này không thêm showing_result → announcing hoặc nhiều job mỗi vòng.
- Test core kiểm guard, deadline và event serialization/replay; SQLite fault injection kiểm rollback ở voice/audit/snapshot rồi reopen; HTTP kiểm restart không provider và retry lệnh cũ khi vòng mới chạy.

## Status

Accepted (2026-11-25, work package 03.06).

## Tài liệu liên quan

- [Durable cancel plan](../../crates/game-engine/plans/06-durable-voice-cancel.md)
- [ADR 0016: command registry](./0016-durable-event-idempotency.md)
- [ADR 0023: Local API worker](./0023-command-api-worker.md)
- [Voice queue](../../crates/voice-runtime/plans/04-audio-queue.md)
