# 01.04 — Leaderboard

## Công việc

- [ ] Aggregate điểm theo user.
- [ ] Đếm số câu đúng và tổng thời gian đúng.
- [ ] Implement tie-break ổn định.
- [ ] Sinh top N và vị trí của một user.
- [ ] Hỗ trợ snapshot/restore.

## Nghiệm thu

- Thứ tự không thay đổi khi replay cùng event log.
- Hai user bằng điểm được phân hạng đúng theo rule đã khóa.

## Tài liệu liên quan

- [Domain plan](../PLAN.md)
- [Scoring plan](./03-scoring.md)
- [Functional flows](../../../docs/architecture/FUNCTIONAL_FLOWS.md)
