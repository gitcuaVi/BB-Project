# Local API

05.01a cung cấp HTTP bootstrap chỉ trên 127.0.0.1 và phục vụ production overlay build. 05.01 còn avatar proxy/audio route; token/role auth, command API và WebSocket sync chưa triển khai.

## Chạy bootstrap

Build overlay theo hướng dẫn của apps/overlay trước, rồi từ repository root:

```sh
cargo run -p live-quiz-local-api --locked -- target/local-api.lock apps/overlay/dist
```

Có thể thêm preferred port làm argument thứ ba. Port đang bị dùng thì chọn ephemeral port; địa chỉ/port/pid được ghi vào metadata file, không có token. Parent directory phải tồn tại và là runtime directory riêng đáng tin cậy. `<lock>.guard` giữ OS lease; `<lock>` đọc được cho discovery cả trên Windows. Không xóa guard file khi process đang chạy. Metadata có thể stale sau crash/trống lúc startup, reader cần retry và probe health.

CLI bắt Ctrl-C để graceful shutdown, clear metadata và thả lease. Kill process cũng thả OS lock; lần bind sau tiếp quản file stale. Chưa có forced shutdown deadline cho connection không hoàn tất.

## Endpoints và readiness

| Route | Hành vi |
|---|---|
| GET /health | 200, JSON status ok |
| GET /ready | 503 mặc định; 200 khi application preflight set_ready(true) |
| GET /overlay | 308 tới /overlay/ |
| GET /overlay/ và assets | Production build với CSP/nosniff/no-store/no-referrer |
| GET /avatar | 503; HTTPS proxy là phần kế tiếp |
| GET /voice/{job} | 503; chờ contract audio 10.04 |

CLI chỉ bootstrap nên giữ readiness false. Embedding app dùng BoundServer::bind, Readiness handle và serve(shutdown_future), không suy ra game ready chỉ từ socket bound. Các handler không gọi Engine hoặc tự quyết định game state.

Host/Origin ngoài local authority bị từ chối, không có CORS allow headers; chưa có token/role auth của 05.02. Overlay assets được load bounded trước serve (512 file, 8 MiB/file, 64 MiB tổng), không phục vụ source maps, hidden paths hoặc symlink. HTTP request chỉ lookup map đã nạp, không mở filesystem path do client gửi. CSP giữ đúng apps/overlay/index.html.

## Kiểm thử và dependency

8 integration tests dùng loopback HTTP thật và subprocess kill/reclaim lease. Toàn Rust workspace 323 test đạt; fmt/Clippy all-targets/all-features -D warnings sạch. CI rust hiện có tự chạy crate mới qua workspace.

Axum 0.8 (lock 0.8.9), Tokio 1 (lock 1.54.1), fs2 0.4 (lock 0.4.3) chỉ nằm ở adapter này. Không đổi dependency của Domain/Engine. [Axum serve/graceful shutdown](https://docs.rs/axum/0.8.9/axum/serve/struct.Serve.html) là API được dùng trong BoundServer. Xem ADR 0018 cho tradeoffs và phần còn lại.

## Tài liệu liên quan

- [Module plan](./PLAN.md)
- [05.01a scope](./plans/01a-bootstrap-overlay.md)
- [ADR 0018](../../docs/decisions/0018-loopback-bootstrap.md)
- [Module dependencies](../../docs/architecture/MODULE_DEPENDENCIES.md)
