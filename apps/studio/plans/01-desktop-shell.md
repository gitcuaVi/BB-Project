# 08.01 — Desktop shell

- [ ] Tauri bootstrap và single-instance lock.
- [x] Khởi động/dừng local runtime qua API native. [08.01a](./01a-local-runtime.md)
- [ ] Tray behavior và graceful exit.
- [ ] Crash dialog và log location.
- [ ] App version/build information.

## Nghiệm thu

- Mở lần hai đưa cửa sổ cũ lên thay vì chạy hai engine.
- Exit an toàn ghi snapshot trước khi dừng.

08.01a đã kiểm lease runtime và checkpoint SQLite trên Windows. Nghiệm thu cửa sổ, tray và thao tác mở lần hai còn thuộc tích hợp Tauri. Bản Windows native cần Microsoft C++ Build Tools và WebView2. [Điều kiện build Tauri trên Windows](https://v2.tauri.app/start/prerequisites/#windows)

Máy Windows dùng để kiểm 08.01a có Rust GNU. Kiểm tra ngày 27/11/2026 chưa tìm thấy Microsoft C++ Build Tools và Windows SDK để chạy nghiệm thu Tauri native.

## Tài liệu liên quan

- [Studio plan](../PLAN.md)
- [TypeScript standards](../../../docs/standards/TYPESCRIPT.md)
- [Recovery plan](../../../crates/game-engine/plans/05-recovery.md)
