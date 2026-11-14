# Module plan: Local API

## Mục tiêu

Phục vụ Control UI và OBS Overlay qua HTTP/WebSocket chỉ trên loopback.

## Work packages

### 05.01 — Server bootstrap

- [ ] Axum server bind `127.0.0.1`.
- [ ] Port selection và lock file.
- [ ] Health/readiness endpoints.
- [ ] Graceful shutdown.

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
