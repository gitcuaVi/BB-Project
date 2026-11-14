# 03.02 — Round state machine

## Công việc

- [ ] PREPARING → COUNTDOWN → ACCEPTING → SCORING.
- [ ] SCORING → ANNOUNCING → SHOWING_RESULT.
- [ ] Dùng monotonic deadlines.
- [ ] Manual close/skip với command hợp lệ.
- [ ] Voice done/timeout chuyển state đúng.

## Nghiệm thu

- Không nhận answer ngoài ACCEPTING.
- Deadline đóng vòng đúng một lần.
- Skip không cộng điểm.

## Tài liệu liên quan

- [Game Engine plan](../PLAN.md)
- [Session state](./01-session-state.md)
- [Scoring plan](../../domain/plans/03-scoring.md)
