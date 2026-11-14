# 07.02 — Overlay state sync

- [ ] WebSocket handshake bằng overlay token.
- [ ] Apply snapshot atomically.
- [ ] Apply delta theo sequence.
- [ ] Phát hiện gap và yêu cầu resync.
- [ ] Reconnect exponential backoff.

## Nghiệm thu

- Refresh Browser Source hiển thị đúng state trong thời gian mục tiêu.
- Delta trùng không tạo effect hai lần.

## Tài liệu liên quan

- [Overlay plan](../PLAN.md)
- [Game State contract](../../../contracts/plans/03-game-state.md)
- [Local API plan](../../../crates/local-api/PLAN.md)
