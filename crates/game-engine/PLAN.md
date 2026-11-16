# Module plan: Game Engine

## Mục tiêu

Điều phối phiên live, vòng chơi, platform event, scoring, voice job và recovery. Đây là nguồn quyết định duy nhất của game local.

## Work packages

1. [x] [Session state machine](./plans/01-session-state.md)
2. [x] [Round state machine](./plans/02-round-state.md)
3. [ ] [Event ingestion](./plans/03-event-ingestion.md)
4. [ ] [Command/idempotency](./plans/04-command-idempotency.md)
5. [ ] [Snapshot/recovery](./plans/05-recovery.md)

03.01 hoàn tất: Engine core/SessionStore port, pin ready game pack version, state/participant ownership, durable lifecycle receipt và final snapshot qua SQLite migration 4. 12 test Engine (gồm property replay 250 seed), 13 test adapter lifecycle; Rust workspace 243 test đạt, fmt/Clippy sạch. Xem [README](./README.md) và [ADR 0013](../../docs/decisions/0013-session-lifecycle-engine.md).

03.02 hoàn tất: monotonic round runtime, inclusive answer window, manual close/skip, Domain scoring, voice ack/timeout và atomic round/lifecycle stop qua SQLite migration 5. Thêm 13 test core vòng (gồm replay 200 seed) và 16 test adapter; hiện có 25 test Engine, 89 test SQLite, 272 test Rust workspace đạt; fmt/Clippy sạch. Xem [ADR 0014](../../docs/decisions/0014-round-runtime-monotonic.md).

Tiếp theo 03.03: event ingestion. Answer buffer/participant registrations giữa checkpoints còn volatile; restart vòng dở chỉ cho safe skip/abort, không tự resume timer/audio. Unified recovery và wire GameCommand adapter thuộc 03.05/Local API 05. Milestone A chưa hoàn tất.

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
