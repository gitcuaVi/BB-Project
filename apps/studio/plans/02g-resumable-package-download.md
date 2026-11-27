# 08.02g — Tải manifest và tiếp tục tải tài nguyên

- [x] Tải manifest theo sync metadata và xác minh chữ ký trước khi dùng danh sách file.
- [x] Tải vào file tạm theo kích thước và SHA-256 của manifest. Tiếp tục bằng Range và If-Range.
- [x] Kiểm HTTP loopback cho gián đoạn, phản hồi Range sai, checksum và redirect sang CDN.

Client dùng device token trong Rust. File tạm thuộc caller và được mở độc quyền trong thời gian tải. Range được ghép khi ETag và Content-Range khớp. Phản hồi 200 thay toàn bộ. Chỉ công nhận file hoàn tất sau khi kiểm checksum. Redirect CDN giữ HTTPS và chỉ gửi bearer tới đúng Cloud origin.

Việc quản lý thư mục file tạm, feed/cursor và giao diện chọn gói thuộc bước đồng bộ Studio tiếp theo.

Bốn bài kiểm HTTP loopback chứng minh mở lại file tải dở rồi ghép phần còn thiếu, lưu gói fixture đã tải vào SQLite, từ chối manifest có key lạ, giữ phần đã tải khi Content-Range không khớp, kiểm checksum và không chuyển bearer sang CDN khác origin. Đã kiểm build Tauri trên Windows GNU.

## Tài liệu liên quan

- [08.02 — Onboarding và preflight](./02-onboarding.md)
- [08.02f — Cache SQLite](./02f-verified-package-cache.md)
- [Cloud Core OpenAPI v1](../../../contracts/openapi/cloud-core.v1.openapi.json)
- [ADR 0036 — Tải tài nguyên theo manifest đã ký](../../../docs/decisions/0036-resumable-package-download.md)
