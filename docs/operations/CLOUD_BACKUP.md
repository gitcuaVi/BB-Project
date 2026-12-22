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

Script in đường dẫn bản sao lưu khi thành công. Thư mục có đuôi `.partial` là bản dở dang, không dùng. Script này không tự xóa bản cũ.

## Sao lưu tự động mỗi ngày

Cloud local bật sẵn việc này qua dịch vụ `backup-daily`; `init.ps1` khởi động nó cùng Cloud và in bản gần nhất.

- Dịch vụ kiểm 5 phút một lần. Ngày nào (tính theo giờ UTC, tức từ 7 giờ sáng Việt Nam) chưa có bản sao lưu thì tạo ngay, nên máy không cần bật vào một giờ cố định.
- Mỗi bản được khôi phục thử như ở mục dưới. Đạt thì bản đó có thêm file `VERIFIED`, rồi các bản cũ bị xóa, giữ lại 14 bản mới nhất.
- Khôi phục thử không đạt thì bản đó vẫn được giữ, không bản cũ nào bị xóa, và log ghi `restore drill failed`.
- Bản tự động nằm trong `infrastructure\local\backups\daily`. Đừng để bản tạo tay ở đó; bản nằm ngoài thư mục này không bao giờ bị xóa.

Kiểm tình trạng: cột STATUS ghi `healthy` khi có bản đã khôi phục thử trong hai ngày gần nhất.

```powershell
docker compose -f infrastructure\local\compose.yaml ps backup-daily
docker compose -f infrastructure\local\compose.yaml logs backup-daily
```

Tùy chỉnh trong `infrastructure/local/.env`, rồi chạy lại `init.ps1`:

| Biến | Tác dụng | Mặc định |
|---|---|---|
| `BACKUP_PATH` | Thư mục chứa bản sao lưu, viết với dấu `/`, ví dụ `E:/sao-luu-live-quiz` | `infrastructure/local/backups` |
| `BACKUP_KEEP` | Số bản tự động được giữ | 14 |

**Bản sao lưu nằm cùng ổ đĩa với Docker thì hỏng ổ là mất cả hai.** Nên đặt `BACKUP_PATH` sang ổ khác. Cũng nên cất riêng một bản `infrastructure/local/.env`: file này giữ khóa ký và không nằm trong bản sao lưu.

## Diễn tập khôi phục

Khôi phục vào một database tạm trên cùng server, kiểm mọi file mà version đã phát hành trỏ tới, rồi xóa database tạm. Database đang chạy không bị đụng tới. Tài khoản cần quyền `CREATEDB`.

```sh
sh infrastructure/backup/drill.sh <thư mục bản sao lưu>
```

Kết quả đúng kết thúc bằng `restore drill passed`. So số user và số version in ra với hệ thống thật.

## Khôi phục Cloud local

Dùng khi dữ liệu trong Docker bị mất hoặc hỏng. Cần đúng file `infrastructure/local/.env` cũ.

```powershell
$compose = 'infrastructure\local\compose.yaml'
docker compose -f $compose down

# Chỉ chạy dòng này khi chắc chắn bỏ dữ liệu hiện có: nó xóa database và file bộ câu hỏi.
docker volume rm live-quiz-cloud_postgres-data live-quiz-cloud_core-packages

docker compose -f $compose up -d --wait postgres
docker compose -f $compose run --rm -v live-quiz-cloud_core-packages:/restored -e PACKAGE_DIR=/restored backup /scripts/restore.sh /backups/daily/<tên bản sao lưu>
pwsh infrastructure\local\init.ps1
```

Đừng xóa volume `live-quiz-cloud_caddy-data`: chứng chỉ sẽ đổi và phải build lại Studio. Nếu các volume không còn sẵn thì bỏ qua dòng xóa.

## Khôi phục hệ thống khác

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
