# Module plan: Game Engine

## Mục tiêu

Điều phối phiên live, vòng chơi, platform event, scoring, voice job và recovery. Đây là nguồn quyết định duy nhất của game local.

## Work packages

1. [x] [Session state machine](./plans/01-session-state.md)
2. [x] [Round state machine](./plans/02-round-state.md)
3. [x] [Event ingestion](./plans/03-event-ingestion.md)
4. [x] [Command/idempotency](./plans/04-command-idempotency.md)
5. [x] [Snapshot/recovery](./plans/05-recovery.md)
6. [x] [Durable cancel voice](./plans/06-durable-voice-cancel.md)
7. [x] [Durable voice replay](./plans/07-voice-replay.md)
8. [x] [Ingress nhiều nguồn cho một phiên](./plans/08-multi-source-ingress.md) — một nguồn cho mỗi nền tảng ([ADR 0055](../../docs/decisions/0055-multi-platform-sessions.md))

03.01 hoàn tất: Engine core/SessionStore port, pin ready game pack version, state/participant ownership, durable lifecycle receipt và final snapshot qua SQLite migration 4. 12 test Engine (gồm property replay 250 seed), 13 test adapter lifecycle; Rust workspace 243 test đạt, fmt/Clippy sạch. Xem [README](./README.md) và [ADR 0013](../../docs/decisions/0013-session-lifecycle-engine.md).

03.02 hoàn tất: monotonic round runtime, inclusive answer window, manual close/skip, Domain scoring, voice ack/timeout và atomic round/lifecycle stop qua SQLite migration 5. Thêm 13 test core vòng (gồm replay 200 seed) và 16 test adapter; hiện có 25 test Engine, 89 test SQLite, 272 test Rust workspace đạt; fmt/Clippy sạch. Xem [ADR 0014](../../docs/decisions/0014-round-runtime-monotonic.md).

03.03 hoàn tất: validate PlatformEvent bằng Connector Core, FIFO bounded/backpressure, trusted receive stamp, comment/gift/engagement/status routing và quarantine/metrics không raw payload. Worker drain backlog trước deadline poll. Thêm 15 integration tests, gồm fixture corpus, burst 10000 lượt, local-time scoring, stale session/round/epoch và store failure/retry. Hiện có 40 test Engine, 287 test Rust workspace đạt; fmt/Clippy sạch. Dependency mới vào Connector Core đúng hướng kiến trúc; serde_json dùng ở runtime, không thêm external crate/version. Xem [ADR 0015](../../docs/decisions/0015-bounded-event-ingestion.md).

03.04 hoàn tất: virtual command receipt registry, expected RoundState guard/fingerprint/replay và EventDedupStore claim trước ingestion dispatch. SQLite dùng unique platform/event ID hiện có, CAS lifecycle/round cursor; retention xóa receipt/identity cùng terminal session, không TTL giữa phiên. Thêm 11 adapter integration tests và nâng ingestion fixture tests cho duplicate của đủ 8 event types. 40 test Engine, 100 test SQLite, 298 test Rust workspace đạt; fmt/Clippy sạch. Không thêm dependency/schema/migration/public contract. Xem [ADR 0016](../../docs/decisions/0016-durable-event-idempotency.md).

03.05 hoàn tất: migration 6 runtime snapshots nguyên tử cùng transition, periodic checkpoint schedule, causal lifecycle/round replay từ snapshot gần nhất, corruption diagnostics/fallback và explicit continue/safely terminate. Continue bỏ vòng chưa chốt hoặc giữ result/cancel voice đã chốt; không phục hồi raw answer đã mất hoặc tự resume timer/audio. Thêm 17 adapter integration tests; 40 test Engine, 117 test SQLite và 315 test Rust workspace đạt, fmt/Clippy sạch. Xem [ADR 0017](../../docs/decisions/0017-runtime-snapshot-recovery.md).

Module hoàn tất 03.01–03.07 (2026-11-25). Local API 05.01–05.04 đã tích hợp command/ingress/state stream. Cancel/replay voice có durable receipt; replay tạo job/deadline mới, giữ result/score và bỏ ACK stale. SQLite rollback/restart/recovery, HTTP, schema-valid WebSocket và Overlay regressions đã đạt; 420 Rust workspace test và 128 Overlay test pass, fmt/Clippy/TS checks/build sạch. Queue/answer buffer và registration sau checkpoint cuối vẫn volatile; continue không chấm lại input đã mất. Recovery UI thuộc Studio 08. Xem [ADR 0028](../../docs/decisions/0028-durable-voice-replay.md).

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
