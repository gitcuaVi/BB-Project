# 0018 — Loopback HTTP bootstrap và readable instance discovery

## Context

Engine core đã hoàn tất; Local API cần listener/readiness/assets trước auth/commands/WebSocket. 05.01 còn avatar/audio adapters; Voice 10.04 chưa có audio stream contract. Tách 05.01a để nghiệm thu bootstrap độc lập, không làm giả media integration.

## Decision

- Crate local-api dùng Axum/Tokio cho read-only HTTP bootstrap, fs2 cho cross-platform OS lock; serde_json đã có. Không thêm HTTP/runtime dependency vào Domain/Engine; chưa nối Engine ở phần này.
- Bind literal 127.0.0.1. Preferred port dùng nếu rảnh; chỉ AddrInUse mới fallback ephemeral. Acquire OS instance lease trước bind; publish host/port/pid sau bind, không có token.
- Tách `<lock>.guard` giữ exclusive lock và `<lock>` chứa readable metadata. Windows exclusive byte locks trên metadata khiến process khác không đọc discovery được; regression test giữ lỗi này. Không remove guard inode; OS release khi crash, metadata stale được owner tiếp ghi đè. Caller dùng runtime directory riêng đáng tin cậy, reader retry metadata khi startup và probe listener.
- Application preflight sở hữu readiness AtomicBool; /health không thay readiness. CLI bootstrap readiness false. Shutdown signal reset readiness, Axum cooperative graceful drain, clear metadata rồi unlock. Chưa áp forced deadline cho stalled connections.
- Preload overlay production bundle có giới hạn; response shared bytes, không mở request path. Extension allowlist, reject symlink/traversal/hidden path, không source map. Index phải chứa CSP hiện tại, response CSP bằng overlay index và thêm nosniff/no-store/no-referrer.
- Host đúng loopback authority/port; Origin nếu có phải local. Bootstrap không có mutating endpoint, CORS allow headers hoặc token. Full ephemeral token/role/auth và wire commands tiếp tục ở 05.02–05.04.
- Avatar/audio routes hiện 503 không fetch/read tùy ý. Tiếp theo avatar HTTPS proxy có timeout/size/type/cache/SSRF policy; audio route chờ audio stream/ack contract 10.04. 05.01 chưa hoàn tất toàn bộ.

## Alternatives

- Bind 0.0.0.0 rồi dựa vào firewall: mở LAN ngoài scope loopback mặc định.
- PID file không OS lock hoặc xóa guard khi shutdown: stale PID/race có thể tạo hai owner.
- Khóa trực tiếp metadata file: Windows chặn reader discovery.
- Truy cập filesystem theo request hoặc phục vụ source map: tăng bề mặt và giữ dữ liệu source ngoài bundle cho phép.
- Invent audio framing trước 10.04: sai dependency/contract-first workflow.

## Consequences

05.01a runnable và có HTTP/subprocess tests; toàn 05.01 vẫn đang làm. Không tuyên bố app live end-to-end, auth, voice playback hoặc avatar fetching. Các dependency mới được khoanh trong Local API và lock file; tests không gọi dịch vụ ngoài.

## Status

Accepted (2026-11-19, work package 05.01a).

## Tài liệu liên quan

- [05.01a](../../crates/local-api/plans/01a-bootstrap-overlay.md)
- [Local API plan](../../crates/local-api/PLAN.md)
- [Voice 10.04](../../crates/voice-runtime/plans/04-audio-queue.md)
- [Axum serve](https://docs.rs/axum/0.8.9/axum/serve/struct.Serve.html)
