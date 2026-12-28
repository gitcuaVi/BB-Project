# 05.04 — WebSocket state sync

## Phạm vi

Phát [GameSnapshot](../../../contracts/json-schema/game-snapshot.v1.schema.json) và [OverlayDelta](../../../contracts/json-schema/overlay-delta.v1.schema.json) v1 tới Overlay và Control UI. Nhận [StateSyncClientMessage](../../../contracts/json-schema/state-sync-client-message.v1.schema.json) theo quy tắc đồng bộ trong [contracts README](../../../contracts/README.md#quy-tắc-đồng-bộ).

Gói này không gồm:

- Comment/connector/participant từ ingestion (06/09): snapshot hiện có `recent_comments`/`connectors` rỗng.
- Voice job thật (10): `voice.current_job` luôn `null`.

## Công việc

- [x] Snapshot handshake: client gửi `hello` trong 10 giây sau khi mở socket.
- [x] Sequence-numbered delta stream: mỗi entity đổi là một delta, entity được thay nguyên khối.
- [x] Resync khi mất sequence: `resync_request` hoặc `hello` lặp lại trả snapshot mới; cursor không replay được cũng nhận snapshot.
- [x] Heartbeat và reconnect policy: server Ping mỗi 15 giây; 45 giây không nhận frame nào thì đóng. Client reconnect theo backoff của Overlay 07.02.
- [x] Bounded outbound queue cho slow client: broadcast 256 message mỗi client. Client chậm bị `Lagged` nhận snapshot thay vì backlog; gửi một message quá 5 giây thì đóng.

## Hành vi

### Route và auth

`/ws/overlay` yêu cầu role overlay, `/ws/control` yêu cầu role control. Token qua `?token=`, ngoại lệ duy nhất theo ADR 0022.

Khi Local API shutdown, cả hai route gửi WebSocket close `1001` để client biết server đang dừng. [08.01a](../../../apps/studio/plans/01a-local-runtime.md)

Native host có thể theo dõi số kết nối đã bắt tay của một overlay client. Bộ đếm tăng sau khi gửi trạng thái ban đầu và giảm khi socket rời vòng lặp. [08.02r](../../../apps/studio/plans/02r-obs-browser-source-connection.md)

| Điều kiện | HTTP |
|---|---|
| Chưa cấu hình `StateSyncApi` | 503 |
| Token sai | 401 |
| Sai role | 403 |
| Không phải upgrade request | 400 |

Host/Origin/Sec-Fetch-Site guard của 05.01 vẫn áp dụng. Message client tối đa 4 KiB. Text sai protocol hoặc `hello` không hợp lệ bị đóng với code 1008; binary frame đóng với 1003.

### View

Engine worker dựng view sau mỗi command và mỗi transition do poll (`build_view`), khi `(session, revision, round_sequence)` đổi:

- `session`: pack đã pin; `completed_rounds_count` = số vòng đã chốt điểm.
- `round`: lấy từ `RoundView` allowlist, không có đáp án trước khi công bố. `null` khi idle, terminal hoặc cần recovery.
  - `timer` dựng từ deadline monotonic của Engine.
  - `answer_stats` trước khi công bố chỉ có số answer đã nhận.
- `leaderboard`: `Leaderboard::top(50)` của Domain.

Local API không tính điểm hay deadline.

### Stream

- `StateStream` có `stream_id` ngẫu nhiên mỗi lần spawn, sequence bắt đầu từ 1, history 256 delta để replay.
- `subscribe` chạy dưới cùng lock với `publish`, nên message khởi đầu (replay hoặc snapshot) và luồng live không mất hay trùng delta.
- `snapshot_version` tăng mỗi lần dựng snapshot.
- Delta phát trước khi command trả kết quả.

### Effect

Effect suy ra từ chuyển state, với `effect_id = "{round_id}:{effect_type}"` để client dedup. Snapshot không chứa effect.

| Effect | Khi nào |
|---|---|
| `round_started` | Vào countdown |
| `time_up` | Rời accepting |
| `winner_revealed` | Vào announcing/showing_result và có winner |

## Validation

6 test mới:

- 4 unit test:
  - Mỗi entity đổi phát đúng một delta, sequence tăng, không phát khi không đổi.
  - Replay phần thiếu; cursor ở head nhận rỗng; khác stream, cursor vượt head hoặc đã evict nhận snapshot.
  - Bảng effect: bảy chuyển state, mỗi effect một lần.
  - Toàn bộ fixture client message valid/invalid, kèm null, sequence vượt giới hạn, resync thiếu cursor.
- 2 WebSocket test với Engine + SQLite thật và clock điều khiển tay. **Mọi message server phát được validate bằng JSON Schema contract** (`jsonschema` + registry `contracts/json-schema`):
  - Một vòng đầy đủ: snapshot → session → preparing (question không có answer) → countdown (timer + effect) → accepting.
  - Disconnect, close + complete, rồi reconnect với cursor: replay đủ delta liên tục, gồm `time_up`. Resync nhận snapshot completed với round `null`.
  - 401/403 theo role; `/ws/control` với stream của lần chạy trước nhận snapshot; `hello` sai bị đóng 1008.

Kết quả: Local API 51 test, Rust workspace 366 test đạt; fmt/Clippy `-D warnings` sạch.

### Client chậm và client im lặng (2026-12-28)

Ba test trong `src/sync/connection_tests.rs` chạy qua socket loopback thật và tự tua đồng hồ:

- Client tụt lại nhận đúng một snapshot, sau đó chỉ nhận delta mới hơn snapshot.
- Client im lặng bị đóng sau 45 giây tính từ frame cuối, kể cả khi frame cuối lệch nhịp Ping.
- Client không gửi gì nhưng trả lời Ping vẫn giữ kết nối.

Hai test đầu tìm ra hai chỗ chạy khác tài liệu, đã sửa trong `ws.rs`:

- Sau snapshot, server vẫn gửi tiếp tối đa 256 delta cũ còn trong queue. Overlay bỏ qua chúng nên không hiển thị sai, nhưng client đang chậm phải nhận thêm dữ liệu thừa. Giờ server đăng ký lại queue cùng lúc lấy snapshot.
- Hạn 45 giây chỉ được xét ở nhịp Ping, nên có thể tới gần 60 giây mới đóng. Studio vì vậy báo Overlay còn kết nối lâu hơn thực tế. Giờ hạn có timer riêng.

### Dependency

- Bật feature `ws` của Axum (kéo theo tungstenite 0.29/sha1/rand).
- Dev-dependency `tokio-tungstenite`, `futures-util` và `jsonschema` (đã có trong workspace) chỉ dùng cho test.
- `RuntimeServices` thay các field rời trong `BootstrapConfig`.

Xem [ADR 0024](../../../docs/decisions/0024-websocket-state-stream.md).

## Tài liệu liên quan

- [Local API plan](../PLAN.md)
- [Command API 05.03](./03-command-api.md)
- [Overlay state sync 07.02](../../../apps/overlay/plans/02-state-sync.md)
- [Game State contract 00.03](../../../contracts/plans/03-game-state.md)
