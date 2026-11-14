# 03.04 — Command và idempotency

## Công việc

- [ ] Command registry theo command_id.
- [ ] Event dedup theo platform/event_id.
- [ ] Reject expected_state không khớp.
- [ ] Cache command result để trả lại khi retry.
- [ ] Expiration policy sau khi session kết thúc.

## Nghiệm thu

- Retry command không tạo transition lần hai.
- Reconnect connector không chấm trùng comment.

## Tài liệu liên quan

- [Game Engine plan](../PLAN.md)
- [Game Command contract](../../../contracts/plans/02-game-command.md)
- [Coding standards](../../../docs/standards/CODING_STANDARDS.md)
