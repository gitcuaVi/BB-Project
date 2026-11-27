# 0031 — Studio sở hữu vòng đời local runtime

## Quyết định

Studio là composition root cho SQLite, Engine worker, Voice Runtime và Local API. Crate `apps/studio/runtime` cung cấp vòng đời cho lớp cửa sổ native. Engine giữ quyền điều khiển game và xử lý recovery theo hợp đồng hiện có.

Lease hệ điều hành trên `runtime.guard` bảo vệ thư mục dữ liệu từ trước store bootstrap đến sau checkpoint. Discovery lease của Local API tiếp tục quản lý địa chỉ loopback. Khi Studio thoát, Local API dừng listener và báo WebSocket đóng với `1001`. Engine worker trả quyền sở hữu Engine cho tác vụ shutdown, ghi checkpoint nếu còn phiên mở rồi đóng SQLite và nhả lease.

Crate kết hợp các module nội bộ và dùng FS2/Tokio phiên bản đã có trong workspace cho lease và lifecycle. Test dùng Reqwest, SQLite và WebSocket client đã có trong workspace để kiểm qua giao diện thật.

## Tài liệu liên quan

- [08.01a — Local runtime](../../apps/studio/plans/01a-local-runtime.md)
- [Quan hệ module](../architecture/MODULE_DEPENDENCIES.md)
- [ADR 0017 — Runtime recovery](./0017-runtime-snapshot-recovery.md)
- [ADR 0018 — Loopback bootstrap](./0018-loopback-bootstrap.md)
