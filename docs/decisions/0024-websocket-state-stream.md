# 0024 — WebSocket state stream do Engine worker publish

## Context

Overlay (07.02) đã implement client theo quy tắc state sync: `hello` kèm cursor, snapshot thay toàn bộ, delta theo sequence, resync khi có gap. Local API cần phía server đáp ứng ba yêu cầu:

- Không chặn Game Engine khi client chậm.
- Không mất hoặc trùng delta giữa handshake và luồng live.
- Không lộ đáp án.

Engine chỉ chạy trên worker thread của 05.03 ([ADR 0023](./0023-command-api-worker.md)).

## Decision

### Publish từ worker

- Engine worker dựng view sau mỗi command và mỗi transition của poll, rồi publish vào `StateStream`.
- Handler WebSocket không chạm Engine; Engine không chờ client.
- View ghép allowlist của Engine (`snapshot`, `round_view`) với Domain (`Leaderboard::top`, `RoundResult`); các type Domain đã serialize đúng contract.

### Stream

- Delta là entity thay đổi, so sánh theo giá trị JSON và thay nguyên khối.
- Effect suy ra từ chuyển state, có `effect_id` cố định.
- Stream giữ `stream_id` ngẫu nhiên mỗi lần chạy và history 256 delta.
- `subscribe` (replay hoặc snapshot, rồi đăng ký broadcast) chạy dưới cùng lock với `publish`.

### Backpressure

Broadcast bounded 256 message mỗi client:

- Client chậm bị `Lagged` nhận snapshot hiện tại, không có backlog vô hạn.
- Gửi một message quá 5 giây thì đóng socket.
- Ping mỗi 15 giây; 45 giây im lặng thì đóng.

### Auth

`/ws/overlay` và `/ws/control` dùng token qua query với role tương ứng (ngoại lệ của ADR 0022). Origin guard giữ nguyên.

### Cấu hình

`BootstrapConfig.services: RuntimeServices` gom voice/commands/state; route thiếu service trả 503.

## Alternatives

- **Worker gửi trực tiếp vào socket**: client chậm sẽ chặn Engine. Không chọn.
- **Event sourcing chi tiết thay cho diff view**: cần Engine phát domain event cho mọi thay đổi hiển thị. Diff view đơn giản hơn và đúng nghĩa "entity thay thế nguyên khối" của contract. Không chọn.
- **Lưu history delta vào SQLite để replay sau restart**: `stream_id` đổi sau mỗi lần restart nên client phải lấy snapshot mới; không cần history bền vững. Không chọn.
- **Heartbeat bằng message JSON**: contract chưa định nghĩa; WebSocket Ping/Pong do browser tự trả lời. Không chọn.

## Consequences

- Overlay và Control UI nhận state thật end-to-end qua Local API. Thời gian refresh mục tiêu của 07.02 giờ đo được.
- View hiện chỉ đổi khi revision/round_sequence đổi. Ingestion (06/09) phải đánh dấu thay đổi participant, answer stats và comment để publish.
- `recent_comments`/`connectors` rỗng và `voice.current_job` luôn `null` cho tới 06/09/10.
- Heartbeat timeout và đường lag có test tự động qua socket thật từ 2026-12-28 ([05.04](../../crates/local-api/plans/04-websocket-sync.md)).
- Thêm feature `ws` của Axum. Không có dependency mới nào vào Domain/Engine.

## Status

Accepted (2026-11-21, work package 05.04).

## Tài liệu liên quan

- [05.04 plan](../../crates/local-api/plans/04-websocket-sync.md)
- [ADR 0023](./0023-command-api-worker.md)
- [Contracts README — Quy tắc đồng bộ](../../contracts/README.md)
- [Overlay state sync 07.02](../../apps/overlay/plans/02-state-sync.md)
