# 00.03 — Game Snapshot và Overlay Delta

## Phạm vi

Hợp đồng đồng bộ trạng thái giữa Game Engine, Control UI và OBS Overlay.

## Công việc

- [ ] Định nghĩa snapshot đầy đủ của session/round/timer/result/leaderboard.
- [ ] Định nghĩa delta cho timer, comment, score, effect và voice state.
- [ ] Thêm `sequence_number` và `snapshot_version`.
- [ ] Quy định client yêu cầu snapshot lại khi mất sequence.
- [ ] Tạo fixture reconnect giữa các state.

## Nghiệm thu

- Overlay dựng đúng state chỉ từ một snapshot.
- Delta gửi lặp không làm nhân đôi comment/effect.

## Tài liệu liên quan

- [Contracts plan](../PLAN.md)
- [Overlay state sync](../../apps/overlay/plans/02-state-sync.md)
- [Local API plan](../../crates/local-api/PLAN.md)
