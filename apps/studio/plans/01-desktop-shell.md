# 08.01 — Desktop shell

- [x] Tauri bootstrap và single-instance lock.
- [x] Khởi động/dừng local runtime qua API native. [08.01a](./01a-local-runtime.md)
- [x] Tray behavior và graceful exit.
- [x] Crash dialog và log location.
- [x] App version/build information.
- [ ] Nghiệm thu build và thao tác desktop trên Windows MSVC.

## Nghiệm thu

- Mở lần hai đưa cửa sổ cũ lên thay vì chạy hai engine.
- Exit an toàn ghi snapshot trước khi dừng.

08.01a đã kiểm lease runtime và checkpoint SQLite. [08.01b](./01b-tauri-host.md) đã kiểm host Tauri với bản Debug Windows GNU. Nghiệm thu Windows MSVC theo dõi riêng trong 08.01b.

## Tài liệu liên quan

- [Studio plan](../PLAN.md)
- [TypeScript standards](../../../docs/standards/TYPESCRIPT.md)
- [Recovery plan](../../../crates/game-engine/plans/05-recovery.md)
