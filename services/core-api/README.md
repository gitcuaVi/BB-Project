# Core API (Laravel)

Cloud control plane của Live Quiz Studio: tài khoản, thiết bị, kho nội dung, publish, Studio sync, session summary và entitlement. Hợp đồng API:

- [cloud-core.v1](../../contracts/openapi/cloud-core.v1.openapi.json): phía Studio.
- [cloud-admin.v1](../../contracts/openapi/cloud-admin.v1.openapi.json): phía tài khoản và quản trị.

Body request được validate bằng chính JSON Schema trong `contracts/json-schema` (`App\Contracts\ContractValidator`), nên deploy phải mang theo thư mục `contracts/` (cấu hình qua `CORE_CONTRACTS_PATH`).

## Chạy local

Yêu cầu PHP 8.3+ với `pdo_sqlite` (test) và `pdo_pgsql` (PostgreSQL). Nếu PHP chưa bật hai extension này, có thể bật theo từng lệnh mà không sửa `php.ini`:

```powershell
cd services/core-api
$env:PHP_INI_SCAN_DIR = (Resolve-Path dev).Path
composer install
composer check   # pint --test, phpstan (level 8), php artisan test
```

Test dùng SQLite in-memory (`phpunit.xml`). Production dùng PostgreSQL (`.env.example`).

SQLite bỏ qua `FOR UPDATE`, nên test đồng thời (`tests/Feature/Concurrency`) chỉ chạy trên PostgreSQL; CI luôn chạy. Chạy ở máy bằng một database tạm:

```powershell
docker run -d --rm --name core-api-test-db -e POSTGRES_USER=test -e POSTGRES_PASSWORD=test -e POSTGRES_DB=test -p 127.0.0.1:55439:5432 postgres:17-alpine
$env:DB_CONNECTION = 'pgsql'; $env:DB_HOST = '127.0.0.1'; $env:DB_PORT = '55439'
$env:DB_DATABASE = 'test'; $env:DB_USERNAME = 'test'; $env:DB_PASSWORD = 'test'
php artisan test tests/Feature/Concurrency
docker stop core-api-test-db
Remove-Item env:DB_*
```

Test dựng lại toàn bộ bảng, nên không trỏ các biến này vào database có dữ liệu.

Production cần chạy scheduler (`php artisan schedule:work` hoặc cron gọi `schedule:run` mỗi phút) để áp dụng retention của session summary.

## Container

`Dockerfile` build từ thư mục gốc repo. Target `production` chạy HTTP ở cổng 8080, sau một TLS proxy; đặt `TRUSTED_PROXIES` thành IP/CIDR của proxy đó để rate limit thấy IP thật. Chạy `php artisan migrate --force` một lần trước khi đổi bản và đúng một tiến trình `php artisan schedule:work`. Chạy cả cụm trên máy: [Chạy Cloud ở local](../../docs/operations/LOCAL_CLOUD.md).

## Tạo admin đầu tiên

API không có đường tự đăng ký. Sau khi migrate, chạy trong container web:

```powershell
docker compose exec core-api php artisan core:create-admin ten@example.com --name="Tên hiển thị"
```

Lệnh hỏi mật khẩu hai lần, không hiện ra màn hình; mật khẩu từ 12 ký tự, tối đa 72 byte (giới hạn của bcrypt). Không truyền mật khẩu bằng đối số vì nó sẽ nằm lại trong lịch sử shell. Email đã có tài khoản thì lệnh dừng, không đổi quyền hay mật khẩu. Mỗi lần tạo ghi audit `admin_created`.

## Đặt lại mật khẩu

Khi quên mật khẩu, chạy trong container web:

```powershell
docker compose exec core-api php artisan core:reset-password ten@example.com
```

Lệnh hỏi mật khẩu mới hai lần, theo cùng quy tắc như lúc tạo admin. Đặt lại xong, mọi phiên đăng nhập cũ của tài khoản hết hiệu lực; vai trò giữ nguyên. Thiết bị Studio đã kích hoạt vẫn hoạt động vì không dùng mật khẩu: nếu nghi tài khoản bị lộ, hãy thu hồi các thiết bị lạ. Mỗi lần đặt lại ghi audit `password_reset`. API chưa có đường để người dùng tự đổi mật khẩu.

## Nhập câu hỏi từ CSV

```powershell
php artisan core:import-questions <file.csv> "Tên bộ" [--category="Nhóm"] [--delete-missing] [--dry-run]
```

Lệnh cập nhật bộ theo file rồi publish. Với Cloud trong Docker local, dùng script và xem cách soạn file ở [Chạy Cloud ở local](../../docs/operations/LOCAL_CLOUD.md#3-nhập-câu-hỏi-của-bạn).

## Bố cục

| Thư mục | Vai trò |
|---|---|
| `app/Identity` | Role và scope, phát/xoay vòng/thu hồi token, activation code, device activation, audit log |
| `app/Catalog` | Authoring bản nháp: quy tắc câu hỏi, display pattern, kiểm ảnh, position, preview trước publish, nhập từ CSV |
| `app/Publishing` | Version immutable, tính semver, JCS (RFC 8785), ký Ed25519, blob store theo SHA-256, rollback |
| `app/Sync` | Change feed theo cursor, ack của device, deprecate/revoke chỉ tiến, Range cho resume download |
| `app/Summaries` | Nhận session summary idempotent, quy tắc nhất quán số liệu, báo cáo admin, retention |
| `app/Entitlements` | Ma trận Free/Pro, billing adapter, grant, snapshot đã ký và thay đổi quyền cùng transaction với audit |
| `app/Http/Controllers/Api/V1` | Controller mỏng: validate body theo contract, gọi service, trả response theo contract |
| `app/Http/Errors` | `CloudErrorCode` (code ↔ category ↔ HTTP status) và body `cloud-api-error` |
| `app/Http/Middleware` | Request ID, xác thực bearer token theo loại subject và scope |

## Bảo mật

- Token và activation code chỉ lưu dưới dạng SHA-256. Response chứa token có `Cache-Control: no-store`.
- Refresh token xoay vòng theo family. Dùng lại token đã xoay sẽ thu hồi cả family và ghi audit `refresh_token_reused`.
- Scope suy ra từ role, không do client tự khai. Device token chỉ có scope `studio.*`.
- Đăng nhập sai email hay sai mật khẩu đều trả `invalid_credentials`, với thời gian xử lý tương đương. Rate limit theo email + IP.
- Audit log không chứa token, mật khẩu, activation code hay email/IP thô.
- Khóa ký package (seed Ed25519) chỉ nằm trong secret manager (`CORE_PACKAGE_SIGNING_SEED`). Tạo bằng `php artisan core:package-signing-key <key_id>`, đưa public key vào danh sách trusted key của Studio. Version đã publish không sửa/xóa được; rollback tạo version mới.
- Snapshot entitlement dùng cùng hạ tầng ký, gắn với device, có grace mặc định 72 giờ (`CORE_ENTITLEMENT_GRACE_HOURS`) và không vượt hạn plan. Cloud tự kiểm quyền tải package premium; admin thay đổi quyền và audit trong cùng transaction.

## Tài liệu liên quan

- [Cloud Core API plan](./PLAN.md)
- [PHP/Laravel standards](../../docs/standards/PHP_LARAVEL.md)
- [Contracts](../../contracts/README.md)
