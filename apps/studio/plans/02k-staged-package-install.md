# 08.02k — Cài gói Cloud qua bộ đệm tải trên đĩa

- [x] Tra metadata theo package ID trong catalog đã đồng bộ của Cloud origin.
- [x] Xác minh manifest, tiếp tục tải file dở và giới hạn bộ nhớ theo từng file.
- [x] Đối chiếu lại catalog trong transaction ghi cache, dọn file tạm sau commit và giữ kết quả cài đặt khi dọn file lỗi.
- [x] Kiểm HTTP loopback cho lượt tải gián đoạn, mở lại SQLite, cài lại và thu hồi trong lúc truyền.
- [x] Kiểm rollback khi tài nguyên trên đĩa bị sửa trước lúc ghi cache.

Native runtime nhận credential và bộ khóa công khai do host cấu hình. WebView sẽ gọi luồng này qua IPC ở work package nối giao diện. Package tải và xác minh xong xuất hiện trong danh sách gói đã cài để người dùng chọn.

## Tài liệu liên quan

- [08.02 — Onboarding và preflight](./02-onboarding.md)
- [08.02g — Tải file có hỗ trợ Range](./02g-resumable-package-download.md)
- [08.02i — Ghi catalog và cursor](./02i-catalog-checkpoint.md)
- [ADR 0039 — Bộ đệm tải gói Cloud](../../../docs/decisions/0039-studio-package-staging.md)
