# 03.07 — Durable voice replay

## Phạm vi và quyết định

Khép replay voice của 05.03/10.04b qua contract command hiện có. Engine sở hữu showing_result → announcing; không chấm lại hoặc sửa RoundResult/leaderboard. Chỉ replay kết quả vòng hiện tại khi session active.

- Job đầu dùng round ID như trước. Replay dùng command ID làm job ID mới, cùng namespace receipt toàn cục; giữ liên kết root round trong queue và causal audit.
- Checkpoint thêm optional `replay_voice_job_id`, mặc định None/không serialize để đọc và tái serialize journal/snapshot cũ. Voice status/deadline áp cho job hiện tại.
- `VoiceReplayed` ghi receipt, queued job và checkpoint nguyên tử bằng bảng hiện có. Không thêm dependency, migration hoặc public contract.
- Replay đặt deadline monotonic mới. Khi epoch đổi sau restart, chỉ replay từ vòng đã kết thúc/recovery đã xử lý mới được rebase clock; không mở lại cửa sổ answer.
- ACK/cancel/timeout phải nhắm job ID hiện tại; ACK job trước bị bỏ qua. Replay trùng command ID trả receipt, không enqueue lần nữa.
- Local API cần provider cho replay mới; receipt cũ vẫn truy lại được khi không có provider. Không tự tiếp tục audio sau restart.

## Công việc

- [x] Engine command, event validation, checkpoint compatibility và deadline/job identity.
- [x] SQLite nhiều voice job cùng round, kiểm projection đầy đủ và rollback/reopen/recovery.
- [x] Queue nhận ID/root do Engine cấp; Local API nối replay/cancel/ACK và manifest đúng round.
- [x] Core, adapter, HTTP/WebSocket và Overlay rendering regression tests.
- [x] Cập nhật transition table, functional flow, plan và [ADR 0028](../../../docs/decisions/0028-durable-voice-replay.md).

## Nghiệm thu

- Replay sau completed/failed/cancelled/timed_out giữ nguyên result/score; replay khi announcing bị từ chối.
- Job ID khác root và những lần replay trước; retry/restart không tạo transition/job thứ hai.
- Job cũ không thể kết thúc job mới; timeout/cancel của replay vẫn cho phép phiên tiếp tục.
- Reopen/restore không phát audio cũ; explicit replay sau recovery có deadline trong epoch mới.

## Kết quả (2026-11-25)

- Regression HTTP trước triển khai trả voice_unavailable; sau triển khai replay accepted, manifest có job mới/round gốc và cancel/ACK kết thúc đúng job.
- Thêm 9 test Rust: 2 core (đủ terminal status/guard/stale ACK/deadline/legacy serialization/epoch), 2 SQLite (rollback 4 điểm, restore/retry/continue, corruption của job cũ), 3 HTTP (artifact/ACK/restart/provider/epoch), 1 schema-valid WebSocket và 1 queue identity sau mất volatile history.
- Thêm 2 test Overlay: phát ID replay mới một lần, bỏ ACK/status cũ/reconnect; giữ nguyên result khi showing_result → announcing, không render timer đáp án.
- 420 test Rust workspace và 128 test Overlay pass. Rust fmt/Clippy all-targets/all-features, TypeScript typecheck/ESLint và Vite build sạch. CI hiện có chạy các test mới; không thêm dependency/schema/migration/public contract.
- Chưa nghiệm thu audio browser/OBS thực tế; OpenAI 10.03 và emergency mute 07.05 vẫn là gói riêng.

## Tài liệu liên quan

- [Game Engine plan](../PLAN.md)
- [Recovery](./05-recovery.md)
- [Local API](../../local-api/plans/03-command-api.md)
- [Voice queue](../../voice-runtime/plans/04-audio-queue.md)
