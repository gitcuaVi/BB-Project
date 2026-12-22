# Sao lưu và khôi phục Cloud

Dành cho người vận hành Core API. Các script nằm trong `infrastructure/backup/` và cần `pg_dump`, `pg_restore`, `psql` cùng phiên bản lớn với server (hoặc mới hơn).

## Bản sao lưu có gì

Mỗi lần chạy tạo một thư mục `core-<giờ UTC>`:

| File | Nội dung |
|---|---|
| `database.dump` | Toàn bộ database (định dạng custom của `pg_dump`) |
| `packages.tar` | File bộ câu hỏi đã phát hành và ảnh của bản nháp |
| `SHA256SUMS` | Checksum, được kiểm trước mỗi lần khôi phục |

Bản sao lưu chứa email và hash mật khẩu của người dùng. Script tạo file chỉ chủ sở hữu đọc được nhưng **không mã hóa**: hãy lưu ở nơi có mã hóa và giới hạn truy cập.

**Không nằm trong bản sao lưu:** `APP_KEY` và khóa ký `CORE_PACKAGE_SIGNING_SEED`. Hai giá trị này phải được giữ riêng trong secret manager. Mất khóa ký thì bộ đã phát hành vẫn dùng được, nhưng muốn phát hành tiếp phải tạo khóa mới và phát hành bản Studio tin khóa đó.

## Biến môi trường

| Biến | Ý nghĩa |
|---|---|
| `PGHOST`, `PGPORT`, `PGUSER`, `PGPASSWORD`, `PGDATABASE` | Kết nối PostgreSQL |
| `BACKUP_DIR` | Nơi chứa các bản sao lưu (`backup.sh`) |
| `PACKAGE_DIR` | Thư mục `storage/app/private` của Core API |

Nếu `CORE_PACKAGE_DISK` trỏ tới S3 thì file bộ câu hỏi không nằm trong `PACKAGE_DIR`; cần dùng versioning của bucket. Phần này chưa làm (16.03).

## Sao lưu

```sh
sh infrastructure/backup/backup.sh
```

Script in đường dẫn bản sao lưu khi thành công. Thư mục có đuôi `.partial` là bản dở dang, không dùng. Script không tự xóa bản cũ và không tự lên lịch.

## Diễn tập khôi phục

Khôi phục vào một database tạm trên cùng server, kiểm mọi file mà version đã phát hành trỏ tới, rồi xóa database tạm. Database đang chạy không bị đụng tới. Tài khoản cần quyền `CREATEDB`.

```sh
sh infrastructure/backup/drill.sh <thư mục bản sao lưu>
```

Kết quả đúng kết thúc bằng `restore drill passed`. So số user và số version in ra với hệ thống thật.

## Khôi phục thật

`restore.sh` chỉ ghi vào database trống và thư mục trống, nên không thể ghi đè nhầm hệ thống đang chạy.

1. Dừng Core API và scheduler để không có dữ liệu mới.
2. Nếu database cũ còn đọc được, sao lưu nó trước.
3. Tạo database mới: `createdb live_quiz_restored`.
4. Chạy với `PGDATABASE` và `PACKAGE_DIR` trỏ tới chỗ mới:
   ```sh
   PGDATABASE=live_quiz_restored PACKAGE_DIR=/srv/packages-restored sh infrastructure/backup/restore.sh <thư mục bản sao lưu>
   ```
5. Trỏ Core API sang database và thư mục mới, rồi chạy `php artisan migrate --force` nếu bản Core API mới hơn bản sao lưu.
6. Mở lại Core API, kiểm `/up` và đăng nhập thử. Giữ database cũ cho tới khi chắc chắn.

Hệ quả sau khi khôi phục về bản cũ:

- Thiết bị kích hoạt hoặc đổi token sau thời điểm sao lưu có thể phải kích hoạt lại.
- Bộ câu hỏi phát hành sau thời điểm sao lưu không còn trên Cloud. Studio đã tải thì vẫn chơi được. Phát hành lại có thể trùng số version với bản Studio đã giữ, nên kiểm trên một Studio trước.

## Thử ở local

Với [Cloud local](./LOCAL_CLOUD.md) đang chạy:

```powershell
docker compose -f infrastructure\local\compose.yaml run --rm backup /scripts/backup.sh
docker compose -f infrastructure\local\compose.yaml run --rm backup /scripts/drill.sh /backups/<tên bản sao lưu>
```

## Tài liệu liên quan

- [Runbook sự cố Cloud, connector và OpenAI](./RUNBOOKS.md)
- [Chạy Cloud ở local](./LOCAL_CLOUD.md)
- [Cloud deployment](../../infrastructure/plans/03-cloud-deployment.md)
