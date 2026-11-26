# 03.05 — Snapshot và recovery

## Công việc

- [x] Snapshot định kỳ và tại transition quan trọng.
- [x] Event replay từ snapshot gần nhất.
- [x] Phát hiện phiên dở dang khi khởi động.
- [x] Workflow continue hoặc safely terminate.
- [x] Corruption detection và fallback snapshot trước.

## Nghiệm thu

- Kill process giữa vòng không làm hỏng database.
- Replay tạo cùng RoundResult và leaderboard.

## Snapshot và replay

Migration 6 thêm runtime_snapshots append-only, checksum SHA-256, schema version 1 và causal lifecycle/round cursor; mỗi payload tối đa 16 MiB. Mỗi session/round transition ghi runtime snapshot cùng transaction với audit/projection/result/voice/final snapshot, lỗi rollback toàn bộ trước publish. Snapshot giống head là no-op; periodic registry update tại cùng cursor tạo version mới.

`CheckpointSchedule::new(interval)` nhận 1–60000 ms, worker gọi poll với clock epoch/monotonic được inject (ví dụ interval 5000 ms). Lần đầu ghi ngay, chưa đến hạn không ghi; fail không advance schedule. Clock chạy lùi/epoch khác bị reject. Không có thread/timer nền trong core. RuntimeSnapshot không chứa raw answer/ingress queue; checkpoint registry cho phép thêm zero-score participant/name update và clock observation trong cửa sổ gốc, không thay deadline/score/join order.

`SessionEngine::restore(store)` trả Engine và optional RuntimeRecoveryReport. Trong một read transaction, reader validate authoritative journals/projections/settlement/voice/final snapshot, chọn snapshot mới nhất hợp lệ rồi replay tail. Snapshot checksum/version/payload/metadata hoặc journal-prefix mismatch tạo diagnostic number/reason và fallback bản cũ; nếu không còn bản hợp lệ, full journal replay. Lỗi SQLite propagate, journal thiếu/hỏng không bị snapshot che đi.

Replay streaming theo session revision N trước các round events được tạo dưới N, round sequence giữ ordering; không dùng UTC hay monotonic epoch cũ để ghép stream. Prefix và journal vẫn được validate đầy đủ; chưa phải fast-start optimization.

## Recovery decision và transition table

Load không tự emit transition/audio hoặc chấm lại. Idle/showing_result đọc lại; paused giữ paused và operator Resume riêng. Unfinished round đánh dấu needs_round_recovery, chặn view/poll/ingestion cho đến quyết định an toàn.

| State được khôi phục | Continue explicit | Safely terminate |
|---|---|---|
| preparing / countdown / accepting_answers / scoring | RoundStopped/RecoveryContinued → idle skipped, không award, giữ điểm các vòng trước | Abort recovery_terminated + round stop + final/runtime snapshot nguyên tử |
| announcing đã commit result | showing_result, cancel voice cũ, giữ nguyên result/leaderboard | Abort, cancel voice và giữ điểm đã commit |
| idle / showing_result | Không cần round transition; có thể Prepare tiếp với epoch mới. Showing_result còn cho explicit ReplayVoice 03.07 với job/deadline mới | Abort qua lifecycle bình thường |
| paused, không unfinished round | Giữ paused, Resume command riêng | Abort qua lifecycle bình thường |

`continue_recovered(command_id)` có durable receipt/idempotency, không mở lại timer hoặc phục hồi buffer rỗng. Skip tiêu thụ câu. `terminate_recovered(command_id, time)` dùng AbortReason recovery_terminated và retry receipt gốc. Ingress queue cũ bị hủy khi worker restart; durable identity 03.04 chặn input replay.

Overlay chỉ render state sau quyết định của Engine; không phát voice cũ khi reconnect/restore. RuntimeSnapshot/RuntimeRecoveryReport chứa Question/answer, không gửi nguyên object ra frontend. Local API/Studio dựng recovery notice và lựa chọn bằng allowlist sau; không có UI code hoặc wire contract mới trong 03.05.

## Nghiệm thu và giới hạn

17 SQLite integration tests kiểm restore đủ 7 round states, no auto-resume, continue/terminate retry và giữ điểm, replay tail cùng RoundResult/leaderboard, periodic registry/checksum dedup/clock guard, latest/all snapshot corruption fallback, valid-checksum score forgery, missing journal fail closed, stale writer, migration rollback/reapply, cascade, raw-answer exclusion, SQL snapshot failure rollback score/voice và subprocess exit giữa recovery transition rollback snapshot/round stop. Các crash/replay tests của 03.01–03.04 vẫn chạy.

40 test Engine, 117 test SQLite và 315 test Rust workspace đạt; fmt/Clippy all-targets/all-features `-D warnings` sạch. Không thêm dependency hoặc public contract/generated type. Raw answers còn volatile: crash sau durable identity trước admission/settlement có thể mất input, Continue bỏ vòng đó; không cam kết exactly-once scoring/recovery raw input. Legacy session thiếu lifecycle audit hoặc journal hỏng bị từ chối, không tự sửa data.

Core module 03 hoàn tất. Tiếp theo [Local API 05.01](../../local-api/PLAN.md); UI/auth/wire mapping/scheduler integration tiếp tục ở module tương ứng. Quyết định: [ADR 0017](../../../docs/decisions/0017-runtime-snapshot-recovery.md).

## Tài liệu liên quan

- [Game Engine plan](../PLAN.md)
- [SQLite Persistence plan](../../persistence-sqlite/PLAN.md)
- [Troubleshooting map](../../../docs/operations/TROUBLESHOOTING_MAP.md)
