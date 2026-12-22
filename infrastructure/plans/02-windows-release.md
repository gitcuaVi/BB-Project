# 16.02 — Windows release

## 16.02a — Installer NSIS chưa ký

- [x] Tauri production build và installer NSIS, cài theo người dùng, không cần quyền admin.
- [x] Script phát hành `infrastructure/release/build-installer.ps1`.
- [ ] Cài, nâng cấp và gỡ thử trên một máy Windows sạch.

Cách build từ một tag đã checkout:

```powershell
$env:LIVE_QUIZ_PACKAGE_TRUSTED_KEYS = '<key-id>=<public key của Cloud>'
pwsh infrastructure\release\build-installer.ps1
```

Địa chỉ Cloud đóng sẵn trong bản build lấy từ `LIVE_QUIZ_BUILT_IN_CLOUD_ORIGIN`; thiếu biến này thì Studio chỉ biết Cloud qua `LIVE_QUIZ_CLOUD_ORIGIN` lúc chạy. Bản dùng với Cloud trong Docker trên cùng máy: chạy script với `-LocalCloud` ([hướng dẫn](../../docs/operations/LOCAL_CLOUD.md#5-cài-studio-bản-chính-thức), [ADR 0059](../../docs/decisions/0059-studio-built-in-local-cloud.md)).

Kết quả nằm ở `apps/studio/src-tauri/target/release/bundle/nsis/`: installer và `release.json` (SHA-256, commit, tag, key ID mà bản này tin).

Quyết định:

- **Tauri CLI ghim trong `apps/studio/package.json`.** Shell vẫn là HTML/JS thuần; package này chỉ để bản build lặp lại được.
- **Script gọi Tauri CLI bằng `node`**, không qua `npx`. Sau `npm install -g npm`, bản `npx.ps1` tự sinh làm mất dấu `--` và `--locked` không tới được Cargo (gặp với npm 11.21.3).
- **Script từ chối build** khi working tree có thay đổi, khi thiếu khóa tin cậy, hoặc khi HEAD đổi giữa chừng. `-AllowDirty` chỉ để thử script.
- **Cài theo người dùng** (`currentUser`) nên không cần admin. Dữ liệu ở `%LOCALAPPDATA%\com.livequizstudio.desktop` nằm ngoài thư mục cài.
- **WebView2** tải lúc cài nếu máy chưa có (`downloadBootstrapper`), nên lần cài đầu trên máy đó cần mạng.

Kiểm ngày 2026-12-22: bản release mở được, phục vụ Overlay đóng gói kèm và chơi trọn một vòng Simulator bằng phím tắt. Installer 5,8 MB, chưa được cài thử.

## Còn lại

- [ ] Code signing: cần chứng chỉ. Khi chưa ký, SmartScreen cảnh báo người dùng, nên chỉ dùng nội bộ.
- [ ] Auto-update có chữ ký và rollback channel: cần khóa ký cập nhật và nơi lưu file.

## Tài liệu liên quan

- [Kế hoạch hạ tầng](../PLAN.md)
- [Studio plan](../../apps/studio/PLAN.md)
- [Chạy Studio ở local](../../docs/operations/LOCAL_RUN.md)
