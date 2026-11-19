# 0017 — Runtime snapshot, causal replay và explicit safe recovery

## Context

03.01–03.04 có lifecycle/round journals, settlement recovery và durable event identities. Raw answer và ingress queue vẫn volatile theo privacy policy. Runtime cần checkpoint registry định kỳ, ghép hai stream theo causal cursor và có quyết định rõ khi người điều khiển tiếp tục phiên sau crash.

## Decision

- Core sở hữu RuntimeRecoveryStore, RuntimeSnapshot và recovery workflow. SQLite implement port; không thêm dependency ngoài, SQL/UI/network vào core hoặc thay public contracts.
- Migration 6 thêm append-only runtime_snapshots: session/revision, round cursor, snapshot number, schema version, typed JSON và SHA-256. Payload tối đa 16 MiB. FK cascade theo lifecycle/session; không sửa migration cũ hoặc format settlement 02.03.
- Session và round transitions ghi runtime snapshot cùng transaction với journal/projection/result/voice/final snapshot. Snapshot lỗi rollback toàn transition trước khi Engine publish state. Snapshot giống head checksum là no-op; thay registry tại cùng cursor tạo checkpoint mới.
- Worker dùng CheckpointSchedule với interval 1–60000 ms (ví dụ 5000 ms), inject epoch/monotonic clock, không có background thread. Lần đầu ghi ngay; tick chưa đến hạn không ghi, lỗi không advance schedule. Checkpoint không serialize queue/answer text. Registry có thể thêm participant zero-score hoặc cập nhật tên; không đổi score/join order/applied rounds/previous ranks. Quan sát monotonic từ answer admission có thể tăng trong cửa sổ gốc mà không đổi deadline/decision.
- SessionEngine::restore đọc một recovery report từ read transaction nhất quán. Reader vẫn validate authoritative journals, checksums, projections, result/voice/final snapshot; snapshot hợp lệ không che missing/corrupt journal.
- Chọn snapshot mới nhất hợp lệ; verify version/checksum/payload/metadata/cursor và so với journal prefix. Invalid snapshot có diagnostic enum/number, thử bản cũ rồi full journal nếu không còn bản hợp lệ. Lỗi SQLite propagate, không coi là snapshot lỗi để bỏ qua.
- Replay tail theo lifecycle revision N trước các round event được tạo dưới revision N, round sequence giữ thứ tự trong stream. Không dùng UTC hay monotonic epoch cũ để ghép stream. Streaming query giữ một state, không materialize toàn journal; vẫn kiểm prefix/journal đầy đủ nên chưa tối ưu fast-start.
- Restore chỉ dựng state; không tự chuyển vòng, cộng điểm, resume timer hoặc phát audio. Idle/showing_result đọc lại; unfinished đánh dấu recovery-required, round_view/poll/ingestion bị chặn theo policy đã có.
- Continue là lựa chọn explicit: RoundStopped/RecoveryContinued có command receipt, unscored preparing/countdown/accepting/scoring → idle skipped không award; announcing đã committed → showing_result/cancelled voice, giữ nguyên result/leaderboard. Skip tiêu thụ câu, không mở lại cửa sổ hoặc nhận lại buffer đã mất. Session vẫn active; paused không có unfinished round, operator Resume riêng. Next Prepare có thể dùng epoch mới sau vòng kết thúc.
- Safely terminate dùng AbortSession reason recovery_terminated, atomic round stop/lifecycle/final/runtime snapshot. Continue/terminate retry trả receipt gốc, không transition lần hai. Ingress queue cũ phải bị hủy khi worker restart; network event vẫn qua durable identity claim 03.04.
- RuntimeSnapshot/RuntimeRecoveryReport chứa Question có answer, chỉ nội bộ. UI tương lai hiển thị recovery notice/lựa chọn bằng allowlist; không gửi nguyên payload ra frontend. Overlay tiếp tục render state do Engine quyết định; reconnect không tự phát lại voice job cũ.

## Alternatives

- Tự score/reopen cửa sổ sau restart: không có raw answer buffer, có thể làm mất người thắng hoặc nhận trùng.
- Tin snapshot rồi bỏ validation journal/projection: có thể che corruption/missing tail.
- Xếp lifecycle/round bằng UTC hoặc Instant cũ: clock có thể thay đổi qua restart, không đủ ordering.
- Lưu raw answers để tiếp tục y hệt: mở rộng privacy/storage policy; không thực hiện trong 03.05.

## Consequences

Core hoàn tất 03.01–03.05; Local API 05/Studio tích hợp UI, auth và wire results sau. Continue giữ điểm đã commit nhưng bỏ vòng chưa chốt, không phải exactly-once recovery của raw input. Legacy unfinished session thiếu lifecycle audit hoặc journal hỏng bị fail closed, không tự sửa dữ liệu; quy trình repair/support nằm ngoài work package. Retention/export profile giữ nguyên, xóa runtime snapshots cùng terminal owner session.

## Status

Accepted (2026-11-19, work package 03.05).

## Tài liệu liên quan

- [03.05 Snapshot/recovery](../../crates/game-engine/plans/05-recovery.md)
- [ADR 0014 Round runtime](./0014-round-runtime-monotonic.md)
- [ADR 0016 Idempotency](./0016-durable-event-idempotency.md)
- [SQLite plan](../../crates/persistence-sqlite/PLAN.md)
