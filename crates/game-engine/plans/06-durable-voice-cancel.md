# 03.06 — Durable cancel voice

## Phạm vi

Khép hạn chế idempotency của `cancel_voice` 05.03/10.04b bằng round command journal hiện có. Không triển khai replay voice, không thêm transition hoặc thay đổi public wire contract.

## Công việc

- [x] Thêm typed `RoundCommand::CancelVoice`; announcing → showing_result giữ nguyên result/score/deadline.
- [x] Journal `VoiceFinished` với command ID và expected round state trong cùng transaction status voice/checkpoint; không thêm migration.
- [x] Local API dùng đường round command có durable receipt; retry sau restart không cần provider và không dừng job mới.
- [x] Test invalid state/guard/deadline, replay/conflict, SQLite reopen và HTTP worker restart.
- [x] Cập nhật plan, functional flow và quyết định journal ([ADR 0027](../../../docs/decisions/0027-durable-voice-cancel-command.md)).

## Nghiệm thu

- Retry cùng command/fingerprint trả duplicate sau restart, không thêm event/điểm/voice job.
- Cùng ID khác round/guard trả command_id_conflict.
- Late ACK không thay kết quả; cancellation sau deadline giữ semantics timed_out hiện có.
- Recovery không tự phát lại audio, Overlay vẫn nhận status terminal.

## Kết quả (2026-11-25)

Regression HTTP trước sửa trả rejected/invalid_transition khi retry sau restart; sau sửa trả duplicate và giữ effect gốc. Thêm 3 test core/SQLite/HTTP; SQLite fault injection kiểm rollback tại voice update, audit insert và snapshot insert. Toàn Rust workspace 411 test pass, fmt/Clippy all-targets/all-features sạch. Không thêm dependency, public contract hoặc migration.

## Tài liệu liên quan

- [Game Engine plan](../PLAN.md)
- [Idempotency 03.04](./04-command-idempotency.md)
- [Local API 05.03](../../local-api/plans/03-command-api.md)
- [Voice queue 10.04](../../voice-runtime/plans/04-audio-queue.md)
