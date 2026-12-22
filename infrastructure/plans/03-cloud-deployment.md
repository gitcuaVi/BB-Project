# 16.03 — Cloud deployment

## 16.03a — Container và Cloud local

- [x] Image Core API: một image cho web, scheduler và migrate; chạy bằng `www-data` ở cổng 8080, không chứa secret, dev dependency hay `.env` (target `production`).
- [x] Stack local: PostgreSQL, Core API, scheduler, Caddy HTTPS. [Hướng dẫn](../../docs/operations/LOCAL_CLOUD.md)
- [x] CI build image và chạy test Core API trên PostgreSQL.

Quyết định:

- **TLS ở proxy phía trước.** Container chỉ nói HTTP. `TRUSTED_PROXIES` phải liệt kê IP/CIDR của proxy, nếu không rate limit đăng nhập và kích hoạt sẽ gộp mọi người dùng vào IP của proxy. Mặc định trống: `X-Forwarded-*` bị bỏ qua.
- **Không chạy `config:cache` trong image** vì lệnh đó ghi secret từ biến môi trường ra đĩa.
- **Không có queue worker**: Core API chưa có job nào. Vai trò nền duy nhất là `schedule:work` (retention). Chỉ chạy một scheduler.
- **Studio chỉ tin CA local khi Cloud ở localhost** ([ADR 0059](../../docs/decisions/0059-studio-built-in-local-cloud.md)). Studio dùng bộ CA công khai đóng sẵn (rustls), không đọc kho chứng chỉ Windows, nên CA cài vào Windows không có tác dụng. Bản debug đọc CA từ `LIVE_QUIZ_CLOUD_DEV_CA`; bản release chỉ có CA được đóng sẵn khi build với `-LocalCloud`.

Kiểm ngày 2026-12-22:

- Client Cloud thật của Studio kích hoạt, làm mới token, đồng bộ và cài bộ đã ký từ stack local. Thiếu CA thì kết nối bị từ chối.
- Bản release build với `-LocalCloud`, mở không có biến môi trường, gọi được Cloud local. Lần thử này lộ ra rằng Cloud local từ chối Studio 0.1.0 (mặc định đòi 1.0.0); đã hạ mức tối thiểu trong `compose.yaml`.
- Chạy trên PostgreSQL lộ ra lỗi: thêm câu hỏi hoặc đổi vị trí câu hỏi luôn trả 500 vì `count(*) … FOR UPDATE`. Đã đổi sang khóa dòng game pack, cùng khóa với Publisher. 120 test đạt trên cả SQLite và PostgreSQL 17.

## 16.03b — Sao lưu và khôi phục

- [x] `backup.sh`, `restore.sh`, `verify.sh`, `drill.sh` trong `infrastructure/backup/`. [Hướng dẫn](../../docs/operations/CLOUD_BACKUP.md)
- [x] Test script trên PostgreSQL dùng một lần (`test.sh`), chạy trong CI.

Quyết định: khôi phục chỉ ghi vào chỗ trống để không thể ghi đè hệ thống đang chạy; database được dump trước file vì file chỉ được thêm; secret không nằm trong bản sao lưu. Đã diễn tập ngày 2026-12-22 trên stack local: 2 user, 1 version và 2 file khôi phục đủ.

## 16.03c — Sao lưu mỗi ngày ở local

- [x] `daily.sh`, `daily-loop.sh`, `daily-health.sh`; dịch vụ `backup-daily` trong stack local. [Hướng dẫn](../../docs/operations/CLOUD_BACKUP.md#sao-lưu-tự-động-mỗi-ngày)

Quyết định:

- **Kiểm định kỳ, không hẹn giờ**, vì máy cá nhân không bật liên tục: lần đầu Cloud chạy trong ngày là có bản sao lưu.
- **Giữ theo số bản, không theo tuổi**: máy tắt một tháng không làm mất bản nào.
- **Chỉ xóa bản cũ sau khi bản mới khôi phục thử thành công**, và chỉ trong thư mục `daily`.
- **Không đưa `.env` vào bản sao lưu** vì nó chứa khóa ký.

## Còn lại

- [ ] Nơi lưu bản sao lưu có mã hóa, ngoài máy đang chạy: cần chọn nơi triển khai.

- [ ] S3 lifecycle và CDN: cần tài khoản cloud.
- [ ] TLS, secret manager và tách môi trường production: cần chọn nơi triển khai.
- [x] Tạo tài khoản admin đầu tiên: [`core:create-admin`](../../services/core-api/README.md#tạo-admin-đầu-tiên), chạy trong container.

## Tài liệu liên quan

- [Kế hoạch hạ tầng](../PLAN.md)
- [Core API](../../services/core-api/README.md)
- [Chạy Cloud ở local](../../docs/operations/LOCAL_CLOUD.md)
