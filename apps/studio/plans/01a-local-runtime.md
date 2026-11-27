# 08.01a — Local runtime của Studio

- [x] Giành lease thư mục dữ liệu trước khi mở SQLite và tạo Engine worker.
- [x] Restore phiên và phục vụ bundle Overlay, control, state sync và fallback audio qua Local API loopback.
- [x] Khi dừng, ngừng nhận kết nối, đóng WebSocket và ghi checkpoint phiên mở trước khi nhả lease.
- [x] Chạy test với SQLite thật trên Windows và đưa vào workflow Rust.

Crate `live-quiz-studio-runtime` nằm tại `apps/studio/runtime`. Studio native sở hữu handle và gọi `StudioRuntime::shutdown` khi thoát. Credential tạo mới mỗi lượt chạy và được cấp cho caller native dưới dạng `LocalSessionToken`. Preflight 08.02 quyết định readiness của buổi live. Runtime bắt đầu với clip fallback offline.

```powershell
cargo test -p live-quiz-studio-runtime --locked
```

Bốn test kiểm startup lỗi nhả lease, lần mở thứ hai bị từ chối ở lớp runtime, WebSocket nhận close frame và shutdown tạo checkpoint dùng được khi restart. Bài restart cũng kiểm token của tiến trình cũ bị từ chối. Việc đưa cửa sổ cũ lên foreground thuộc single-instance của Tauri.

## Tài liệu liên quan

- [Studio Desktop shell](./01-desktop-shell.md)
- [Local API](../../../crates/local-api/PLAN.md)
- [ADR 0031](../../../docs/decisions/0031-studio-runtime-ownership.md)
