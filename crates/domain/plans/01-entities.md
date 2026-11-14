# 01.01 — Entities và value objects

## Công việc

- [ ] Tạo ID types: SessionId, RoundId, QuestionId, UserId, EventId.
- [ ] Tạo Question, AnswerEvent, RoundResult và LeaderboardEntry.
- [ ] Tạo enum QuestionType, Difficulty và RoundState.
- [ ] Dùng newtype cho milliseconds và score.
- [ ] Validate invariant ngay khi tạo object.

## Nghiệm thu

- Không thể tạo question duration bằng 0.
- Không thể tạo ID rỗng hoặc score âm.
- Domain type serialize theo contract v1.

## Tài liệu liên quan

- [Domain plan](../PLAN.md)
- [Rust standards](../../../docs/standards/RUST.md)
- [Contract rules](../../../docs/architecture/CONTRACT_RULES.md)
