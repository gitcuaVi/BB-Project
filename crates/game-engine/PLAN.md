# Module plan: Game Engine

## Mục tiêu

Điều phối phiên live, vòng chơi, platform event, scoring, voice job và recovery. Đây là nguồn quyết định duy nhất của game local.

## Work packages

1. [x] [Session state machine](./plans/01-session-state.md)
2. [ ] [Round state machine](./plans/02-round-state.md)
3. [ ] [Event ingestion](./plans/03-event-ingestion.md)
4. [ ] [Command/idempotency](./plans/04-command-idempotency.md)
5. [ ] [Snapshot/recovery](./plans/05-recovery.md)

03.01 hoàn tất: Engine core/SessionStore port, pin ready game pack version, state/participant ownership, durable lifecycle receipt và final snapshot qua SQLite migration 4. 12 test Engine (gồm property replay 250 seed), 13 test adapter lifecycle; Rust workspace 243 test đạt, fmt/Clippy sạch. Xem [README](./README.md) và [ADR 0013](../../docs/decisions/0013-session-lifecycle-engine.md).

Round runtime/timer/scoring/voice chưa triển khai, lifecycle load không tự resume timer/audio. Participant registrations giữa lifecycle checkpoints còn volatile; durable ingestion, unified round/session recovery và wire GameCommand adapter thuộc các work package sau. Milestone A chưa hoàn tất.

## Tiêu chí hoàn thành module

- Mọi transition có event log.
- Không có UI code hoặc platform-specific code.
- Replay event log tạo cùng snapshot.
- Voice timeout không làm treo vòng.

## Tài liệu liên quan

- [Domain plan](../domain/PLAN.md)
- [Rust standards](../../docs/standards/RUST.md)
- [Functional flows](../../docs/architecture/FUNCTIONAL_FLOWS.md)
- [Hướng dẫn đọc code](../../docs/operations/READING_GUIDE.md)
