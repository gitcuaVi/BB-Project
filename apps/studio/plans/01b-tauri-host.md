# 08.01b — Host Tauri trên Windows

- [x] Nối cửa sổ và tray Tauri với `StudioRuntime` đã kiểm ở 08.01a.
- [x] Thêm thông tin phiên bản, profile và kiến trúc trong tiêu đề. Hiển thị vị trí `logs/studio.log` từ tray.
- [x] Thêm dialog cho lỗi khởi động hoặc lưu phiên khi thoát. Rust panic để lại marker và hiển thị dialog ở lần mở tiếp theo.
- [x] Nghiệm thu trên Windows với thao tác mở lần hai, đóng xuống tray và thoát qua tray.

Host dùng crate riêng tại `apps/studio/src-tauri`. Tauri 2 đảm nhiệm cửa sổ và tray, plugin single-instance chuyển thao tác mở lần hai về cửa sổ đang chạy, plugin dialog hiển thị lỗi native. Hai plugin chạy ở Rust. Trang shell tĩnh được nhúng vào app. `tauri-build` sao chép bundle Overlay sang thư mục tài nguyên. Lockfile riêng giữ các dependency GUI ngoài workspace Engine và cho phép host khai báo Rust tối thiểu riêng. CI `studio` build Windows và CI `security` audit cả hai Rust lockfile.

Build Overlay trước rồi build host từ repo root trong môi trường Rust MSVC có Microsoft C++ Build Tools và Windows SDK. [Điều kiện build Tauri trên Windows](https://v2.tauri.app/start/prerequisites/#windows)

```powershell
npm --prefix apps/overlay ci
npm --prefix apps/overlay run build
cargo build --manifest-path apps/studio/src-tauri/Cargo.toml --locked --target x86_64-pc-windows-msvc
```

Kiểm phiên bản trong tiêu đề, đóng cửa sổ bằng nút X và mở chương trình lần hai. Process đầu tiên phải hiện lại cửa sổ. Từ tray, xem vị trí nhật ký và chọn **Thoát Studio**. Startup và shutdown thành công được ghi vào nhật ký. Checkpoint SQLite và đóng WebSocket đã được kiểm tự động ở [08.01a](./01a-local-runtime.md).

## Kiểm tra ngày 27/11/2026

- Bản Debug Windows GNU qua `cargo check`, `cargo clippy --all-targets -- -D warnings` và `cargo build --locked`. `actionlint` kiểm hai workflow Studio và security.
- Smoke test trên desktop kiểm tiêu đề, health endpoint, HTML và JS của Overlay, hành vi ẩn cửa sổ, mở lần hai và dialog vị trí nhật ký. Lệnh thoát từ menu native dừng runtime và xóa nội dung tệp discovery. Ở lần mở tiếp theo, host phát hiện marker panic mô phỏng, xóa marker và hiển thị dialog.
- Bản GNU khởi chạy từ thư mục thiếu bundle Overlay hiện dialog lỗi, ghi nguyên nhân vào `logs/studio.log` và thoát với mã `1` sau khi đóng dialog. Tệp discovery vẫn rỗng.
- WebView2 ghi cảnh báo dọn lớp cửa sổ `Chrome_WidgetWin_0` (1412) khi thoát bản Debug. Process vẫn thoát và log xác nhận runtime đã dừng.
- Audit Rust lockfile của host không tìm thấy lỗ hổng đã biết và báo sáu cảnh báo dependency gián tiếp. Cảnh báo `glib` thuộc dependency ngoài target Windows.
- Máy kiểm có Rust GNU, Rust MSVC và WebView2. Lượt kiểm desktop dùng bản GNU. Build MSVC vẫn cấu hình trong workflow Studio và chờ CI sau khi push.

## Tài liệu liên quan

- [Desktop shell](./01-desktop-shell.md)
- [Local runtime](./01a-local-runtime.md)
- [ADR 0003 — Tauri desktop shell](../../../docs/decisions/0003-tauri-desktop-shell.md)
- [Tauri single-instance](https://v2.tauri.app/plugin/single-instance/)
- [Tauri system tray](https://v2.tauri.app/learn/system-tray/)
