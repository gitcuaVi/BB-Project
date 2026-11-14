# 03.01 — Session state machine

## Công việc

- [ ] Định nghĩa SessionState và transition table.
- [ ] Start/pause/resume/complete/abort.
- [ ] Pin game pack version khi start.
- [ ] Quản lý participant registry và leaderboard.
- [ ] Emit session domain events.

## Nghiệm thu

- Không start hai session đồng thời trong một runtime.
- Abort luôn tạo final snapshot và audit event.

## Tài liệu liên quan

- [Game Engine plan](../PLAN.md)
- [Round state](./02-round-state.md)
- [Functional flows](../../../docs/architecture/FUNCTIONAL_FLOWS.md)
