# 0023 — Command API qua một Engine worker thread

## Context

Studio cần gửi `GameCommand` v1 tới Game Engine qua Local API. Có bốn ràng buộc:

- `SessionEngine` là đồng bộ, và store SQLite là blocking (`rusqlite::Connection` không `Sync`).
- Chỉ một owner được mutate session state.
- Timer vòng chỉ tiến khi có ai gọi `poll_round`.
- Engine chỉ cache accepted receipt. Contract yêu cầu retry một command bị rejected phải nhận lại `duplicate` với error gốc ([03.04](../../crates/game-engine/plans/04-command-idempotency.md) giao phần này cho Local API).

## Decision

### Worker thread

- `CommandRuntime::spawn(engine, classify, clock, config)` chuyển Engine sang một thread riêng, nhận command qua `std::sync::mpsc::sync_channel` bounded.
- HTTP handler `try_send` (queue đầy → 503) rồi chờ tokio oneshot với timeout (quá hạn → `command_timeout`). Handler không bao giờ chạm vào Engine.
- Cùng worker poll timer vòng theo chu kỳ, với `RuntimeClock` inject: monotonic cho game time, UTC cho audit/`processed_at`. Mỗi lần poll tối đa 8 transition để command không bị chặn lâu.

### Cache kết quả

- Cache kết quả ở Local API: bounded 4096 entry, key `command_id`, fingerprint gồm action + `expected_state` (không gồm `issued_at`/`actor`).
- Cache cả accepted lẫn rejected nghiệp vụ. Không cache lỗi tạm thời và lỗi validation.

### Phân loại lỗi store

- Local API không phụ thuộc adapter persistence. Embedding app truyền `fn(&S::Error) -> StoreFailure`.
- Code cụ thể suy từ ngữ cảnh command, vì SQLite trả cùng `GamePackUnavailable` cho pack/câu không sẵn sàng.

### Voice command

`replay_voice`/`cancel_voice` trả `voice_unavailable` cho tới khi Engine có voice command và Voice Runtime 10 tồn tại. Không giả lập transition.

### Route

`POST /control/commands`, chỉ role control, HTTP 200 cho mọi business outcome. Chưa có OpenAPI local-control. Schema GameCommand/GameCommandResult là contract; path được ghi trong README/plan của Local API.

## Alternatives

- **`tokio::task::spawn_blocking` cho mỗi request**: vi phạm yêu cầu một owner duy nhất, và cần `Mutex` quanh Engine giữ qua I/O. Không chọn.
- **Async Engine**: phải viết lại core và store; Engine được thiết kế đồng bộ, không tự tạo thread/timer. Không chọn.
- **Chỉ dựa vào receipt của Engine**: rejected command retry sẽ bị chạy lại và có thể ra kết quả khác khi state đã đổi, trái contract. Không chọn.
- **Local API import persistence-sqlite để map lỗi**: tạo dependency adapter→adapter và khóa vào SQLite. Không chọn.
- **Thêm UTC vào `RoundEvent`**: đổi format journal và migration của Engine/SQLite đã phát hành, nằm ngoài 05.03. Để work package Engine riêng nếu cần.

## Consequences

- Command API chạy được end-to-end với Engine + SQLite thật. Studio (08) chỉ cần nối `LocalAuth` + `CommandRuntime` vào `BootstrapConfig.commands`.
- Ingestion connector/simulator (06/09) sẽ đi vào cùng worker, giữ một owner.
- Duplicate của round command sau restart, hoặc sau khi entry bị evict khỏi cache, dùng `processed_at` lúc tra cứu thay vì giá trị gốc. Effect và state vẫn đúng. Rejection bị evict có thể được xử lý lại; 4096 entry đủ cho một phiên tối đa 500 vòng.
- Cancel/replay voice chưa dùng được; Studio phải hiển thị `voice_unavailable`.
- Local API thêm dependency `live-quiz-game-engine`. Dev-dependency `live-quiz-persistence-sqlite`/`rusqlite` chỉ dùng cho test.

## Status

Accepted (2026-11-21, work package 05.03).

## Tài liệu liên quan

- [05.03 plan](../../crates/local-api/plans/03-command-api.md)
- [ADR 0016](./0016-durable-event-idempotency.md)
- [ADR 0022](./0022-local-session-auth.md)
- [Contracts README](../../contracts/README.md)
