# 00.02 — Game Command

## Phạm vi

Command từ Studio tới Game Engine: tạo phiên, chuẩn bị câu, bắt đầu, đóng, bỏ qua, phát lại voice và kết thúc.

## Công việc

- [x] Định nghĩa `command_id`, `session_id`, `expected_state` và payload.
- [x] Định nghĩa command result: accepted, rejected, duplicate.
- [x] Chuẩn hóa error code, không dùng error text để điều khiển logic.
- [x] Tạo fixture cho transition hợp lệ và không hợp lệ.

## Nghiệm thu

- Gửi lại cùng `command_id` không chạy hai lần.
- Command sai state bị từ chối với error code xác định.

Ở cấp contract, hai tiêu chí trên được thể hiện bằng result `duplicate` (trả lại kết quả gốc) và `invalid_transition`/`expected_state_mismatch` kèm `actual_state`. Việc Engine thực sự không chạy hai lần được nghiệm thu tại [03.04](../../crates/game-engine/plans/04-command-idempotency.md).

## Kết quả

- Schema: [game-command.v1](../json-schema/game-command.v1.schema.json), [game-command-result.v1](../json-schema/game-command-result.v1.schema.json), từ vựng dùng chung [game-vocabulary.v1](../json-schema/shared/game-vocabulary.v1.schema.json).
- Fixtures: `game-command` 12 valid / 13 invalid; `game-command-result` 9 valid / 9 invalid.
- Bảng error code ↔ category và bảng transition kỳ vọng: [contracts README](../README.md#gamecommand-v1-và-gamecommandresult-v1).
- Quyết định: không cho `pause_session` giữa vòng; `skip_round` đưa round về `idle`; command có thêm `pause/resume/abort_session` và `cancel_voice` theo plan 03.01 và 05.03.

## Tài liệu liên quan

- [Contracts plan](../PLAN.md)
- [Contract rules](../../docs/architecture/CONTRACT_RULES.md)
- [Game Engine plan](../../crates/game-engine/PLAN.md)
