# 05.01a — Loopback bootstrap và overlay assets

## Phạm vi

Tách phần bootstrap có thể nghiệm thu trước media adapters. 05.01b tiếp tục avatar HTTPS proxy; route audio phụ thuộc contract mới tại Voice Runtime 10.04. Không đánh dấu toàn bộ 05.01 hoàn tất khi hai phần này chưa xong.

## Công việc

- [x] Axum bind cố định 127.0.0.1, preferred port/fallback ephemeral.
- [x] OS instance lease và metadata discovery không token.
- [x] Health/readiness riêng biệt, graceful shutdown.
- [x] Phục vụ production overlay build tại /overlay/ với CSP hiện tại.
- [x] HTTP integration tests và process-kill lock recovery.

## Hành vi

BoundServer không nhận configurable bind address. Lấy OS lock trước bind, fallback port chỉ khi preferred port đang dùng; lỗi khác propagate. File `<lock>.guard` giữ exclusive lease, file `<lock>` chứa schema_version/host/port/pid và vẫn đọc được trên Windows. Giữ file guard sau unlock để tránh hai inode/owner; crash thả OS lease, owner mới ghi đè metadata stale. Reader retry nếu metadata trống/chưa ghi xong khi startup; file không phải chứng cứ owner còn sống. Caller cung cấp runtime directory riêng đáng tin cậy, tạo parent trước khi bind. Không lưu token trong discovery.

GET /health trả status ok; GET /ready 503 mặc định, 200 khi application preflight gọi Readiness::set_ready(true). CLI bootstrap không có Engine integration nên readiness giữ false. Shutdown future ngừng listener, reset readiness, đợi Axum graceful completion và clear metadata trước thả lease. Đây là cooperative graceful shutdown, chưa có forced drain deadline cho connection lỗi.

OverlayAssets::load đọc production build trước serve: tối đa 512 file, 8 MiB/file, 64 MiB tổng, depth 8; reject symlink, thiếu index/CSP. Chỉ nạp extension assets allowlist, không source map/arbitrary file. Serve theo map bộ nhớ, không mở path từ request; reject dot/traversal/backslash. Shared bytes không copy toàn asset theo request. CSP bằng apps/overlay/index.html, thêm nosniff/no-store/no-referrer. /overlay redirect tới /overlay/ để relative asset URL đúng.

Host phải đúng loopback authority/port; Origin nếu có phải cùng local origin, không trả CORS allow headers. Đây là guard tối thiểu cho bootstrap read-only, không thay ephemeral token/role/auth của 05.02. Chưa có command/WebSocket/Engine mutation. /avatar và /voice/{job} trả 503, không fetch URL hoặc đọc audio tùy ý khi adapter/contract chưa có.

## Validation

8 test gồm HTTP health/readiness, CSP/MIME/relative redirect/source-map/traversal, foreign Origin/Host, port fallback, duplicate owner không sửa metadata, media unavailable, asset limit/CSP và subprocess kill/reclaim lease. Windows regression test bảo đảm discovery đọc được khi OS lock đang giữ.

Dependency mới: Axum cho HTTP router/serve, Tokio cho async network/shutdown, fs2 cho OS file lock an toàn trên Windows/Linux; serde_json đã có trong workspace. Chỉ Local API import; không thêm HTTP/runtime dependency vào Domain/Engine. Chi tiết: [ADR 0018](../../../docs/decisions/0018-loopback-bootstrap.md).

## Tài liệu liên quan

- [Local API plan](../PLAN.md)
- [Voice audio queue 10.04](../../voice-runtime/plans/04-audio-queue.md)
- [Overlay audio plan](../../../apps/overlay/plans/05-audio-effects.md)
