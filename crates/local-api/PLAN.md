# Module plan: Local API

## Mục tiêu

Phục vụ Control UI và OBS Overlay qua HTTP/WebSocket chỉ trên loopback.

## Work packages

### 05.01 — Server bootstrap

- [x] Axum server bind `127.0.0.1`.
- [x] Port selection và lock file.
- [x] Health/readiness endpoints.
- [x] Graceful shutdown.
- [x] Phục vụ overlay build tại `/overlay/`, kèm header CSP giống `apps/overlay/index.html`.
- [x] Avatar proxy `GET /avatar?src=<https-url>` cho Overlay (07.04): chỉ https, giới hạn kích thước và định dạng ảnh, có cache, timeout.
- [ ] Route audio voice `GET /voice/{job_key}` cho Overlay (07.05), theo contract00.05/10.04; job_key là canonical base64url của UTF-8 opaque voice_job_id.

05.01 đang thực hiện. [05.01a — Bootstrap và overlay](./plans/01a-bootstrap-overlay.md) đã hoàn tất: runnable Axum binary/library, OS guard lease và readable discovery metadata trên Windows, HTTP health/readiness, graceful shutdown và bounded overlay assets/CSP. 8 integration tests, 323 test Rust workspace đạt; fmt/Clippy sạch. Dependency mới Axum/Tokio/fs2 chỉ trong Local API; xem [ADR 0018](../../docs/decisions/0018-loopback-bootstrap.md).

[05.01b — Avatar proxy](./plans/01b-avatar-proxy.md) hoàn tất: HTTPS public-address/DNS-pinning policy, no redirects/proxy/credentials, bounded raster decode/re-encode PNG, memory cache, deadline và concurrency backpressure. Thêm 13 tests; Local API 21 tests, Rust workspace 336 tests đạt, fmt/Clippy sạch. Dependency mới Reqwest/Rustls và image chỉ trong adapter; xem [ADR 0019](../../docs/decisions/0019-bounded-avatar-proxy.md).

05.01 còn audio route, hiện503. Contract prerequisite đã hoàn tất tại [00.05](../../contracts/plans/05-voice-playback.md): bounded WAV/manifest và playback ACK, [OpenAPI local voice](../../contracts/openapi/local-voice.v1.openapi.json). Tiếp theo 05.01c triển khai bounded artifact serving/ACK port theo contract; auth/producer chưa configured phải fail closed. Voice queue/producer vẫn thuộc [10.04](../voice-runtime/plans/04-audio-queue.md). Chưa nối Engine, auth hoặc WebSocket; CLI readiness giữ false, toàn 05.01 chưa hoàn tất.

### 05.02 — Authentication

- [ ] Tạo ephemeral local session token.
- [ ] Phân role control/overlay.
- [ ] CORS deny-by-default.
- [ ] Reject Origin không hợp lệ.

### 05.03 — Command API

- [ ] Start/stop session.
- [ ] Prepare/start/close/skip round.
- [ ] Replay/cancel voice.
- [ ] Mapping domain error thành stable error code.

### 05.04 — WebSocket sync

- [ ] Snapshot handshake.
- [ ] Sequence-numbered delta stream.
- [ ] Resync khi mất sequence.
- [ ] Heartbeat và reconnect policy.
- [ ] Bounded outbound queue cho slow client.

## Nghiệm thu

- LAN client không truy cập được theo cấu hình mặc định.
- Overlay reconnect nhận snapshot hiện tại.
- Slow overlay không chặn Game Engine.

## Tài liệu liên quan

- [Game Engine plan](../game-engine/PLAN.md)
- [Contract rules](../../docs/architecture/CONTRACT_RULES.md)
- [Rust standards](../../docs/standards/RUST.md)
- [Overlay plan](../../apps/overlay/PLAN.md)
