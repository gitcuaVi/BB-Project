# 0003 — Tauri desktop shell

## Trạng thái

Chấp nhận cho 08.01b. Nghiệm thu host trên Windows MSVC được theo dõi trong work package.

## Bối cảnh

Studio cần một cửa sổ desktop và tray để điều khiển vòng đời local runtime. Build và kiểm thử Engine cần chạy độc lập với toolchain và thư viện giao diện Windows.

## Quyết định

Tauri 2 dùng WebView2 cho cửa sổ chính và native tray trên Windows. Plugin single-instance chuyển thao tác mở lại về cửa sổ đang chạy. Plugin dialog hiển thị thông báo lỗi và đường dẫn nhật ký. Rust host sở hữu `StudioRuntime` và yêu cầu shutdown trước khi cho phép process thoát. Trang shell được nhúng vào host và chưa có quyền gọi lệnh native từ WebView.

## Phương án đã cân nhắc

Đưa Tauri vào workspace Engine giúp dùng một lockfile. Workspace riêng cho host cho phép CI và môi trường headless tiếp tục dùng toolchain hiện tại, đồng thời MSRV của plugin Tauri được quản lý riêng.

## Hệ quả

CI Studio build Overlay và Rust host trên Windows. Cả hai Rust lockfile được audit trong CI. Host đóng gói tài nguyên Overlay và cần Microsoft C++ Build Tools, Windows SDK cùng WebView2 cho build và nghiệm thu Windows MSVC.

## Tài liệu liên quan

- [08.01b — Host Tauri trên Windows](../../apps/studio/plans/01b-tauri-host.md)
- [ADR 0031 — Studio sở hữu vòng đời local runtime](./0031-studio-runtime-ownership.md)
- [Điều kiện build Tauri trên Windows](https://v2.tauri.app/start/prerequisites/#windows)
