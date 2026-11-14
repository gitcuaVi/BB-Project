# 01.03 — Chấm đáp án và tính điểm

## Công việc

- [ ] Chấm đúng/sai theo QuestionType.
- [ ] Kiểm tra cửa sổ `accept_from`/`accept_until`.
- [ ] Áp dụng first-answer policy.
- [ ] Tính base score và speed bonus bằng integer.
- [ ] Trả reason code cho mọi đáp án bị loại.

## Nghiệm thu

- Boundary timestamp được test rõ inclusive/exclusive.
- Điểm không overflow và không âm.
- Một user không nhận điểm hai lần trong một vòng.

## Tài liệu liên quan

- [Domain plan](../PLAN.md)
- [Answer normalization](./02-answer-normalization.md)
- [Game Engine plan](../../game-engine/PLAN.md)
