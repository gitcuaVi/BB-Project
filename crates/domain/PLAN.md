# Module plan: Rust Domain

## Mục tiêu

Chứa quy tắc game thuần Rust, không phụ thuộc database, HTTP, nền tảng hay OpenAI.

## Work packages

1. [Entities và value objects](./plans/01-entities.md)
2. [Chuẩn hóa đáp án](./plans/02-answer-normalization.md)
3. [Chấm đáp án và điểm](./plans/03-scoring.md)
4. [Leaderboard](./plans/04-leaderboard.md)
5. [Domain tests](./plans/05-domain-tests.md)

Port bổ sung cho SQLite 02.02: `repository::RoundResultRepository` và `RoundSettlement` chỉ chứa type nghiệp vụ, không có SQL/I/O implementation. Phạm vi và nghiệm thu nằm trong [02.02 Repository adapters](../persistence-sqlite/plans/02-repository-adapters.md); quyết định tại [ADR 0010](../../docs/decisions/0010-atomic-round-settlement.md).

SQLite 02.03 bổ sung `recovery::SettledSession`, `EventSequence`, `ClockEpochId` và port `SessionRecoveryRepository`. Reducer thuần chỉ khôi phục result/leaderboard đã chốt, không điều khiển state/timer live. 6 test gồm replay với 250 seed và snapshot ở đầu/giữa/cuối; xem [02.03](../persistence-sqlite/plans/03-snapshot-event-log.md) và [ADR 0011](../../docs/decisions/0011-settled-session-recovery.md).

## Tiêu chí hoàn thành module

- Domain crate không import adapter/network/database crate.
- Cùng input luôn tạo cùng output.
- Không dùng wall clock trực tiếp trong domain.
- Unit và property-based tests đạt.

## Tài liệu liên quan

- [Chỉ mục triển khai](../../IMPLEMENTATION_INDEX.md)
- [Rust standards](../../docs/standards/RUST.md)
- [Module dependencies](../../docs/architecture/MODULE_DEPENDENCIES.md)
- [Functional flows](../../docs/architecture/FUNCTIONAL_FLOWS.md)
