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

Production cần chạy scheduler (`php artisan schedule:work` hoặc cron gọi `schedule:run` mỗi phút) để áp dụng retention của session summary.

## Bố cục

| Thư mục | Vai trò |
|---|---|
| `app/Identity` | Role và scope, phát/xoay vòng/thu hồi token, activation code, device activation, audit log |
| `app/Catalog` | Authoring bản nháp: quy tắc câu hỏi, display pattern, kiểm ảnh, position, preview trước publish |
| `app/Publishing` | Version immutable, tính semver, JCS (RFC 8785), ký Ed25519, blob store theo SHA-256, rollback |
| `app/Sync` | Change feed theo cursor, ack của device, deprecate/revoke chỉ tiến, Range cho resume download |
| `app/Summaries` | Nhận session summary idempotent, quy tắc nhất quán số liệu, báo cáo admin, retention |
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

## Tài liệu liên quan

- [Cloud Core API plan](./PLAN.md)
- [PHP/Laravel standards](../../docs/standards/PHP_LARAVEL.md)
- [Contracts](../../contracts/README.md)
