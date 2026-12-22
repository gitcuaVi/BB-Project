# 12.01 — Identity và devices

- [x] User authentication và refresh token.
- [x] Role/permission admin/editor/streamer.
- [x] Device activation và revoke.
- [x] Rate limit và audit login.
- [x] Studio token rotation.

## Nghiệm thu

- Device revoked không sync mới được.
- Token/scopes tuân theo least privilege.

## Kết quả

- **Khung dự án:**
    - Laravel 13 tại `services/core-api`, chỉ có API (không view/frontend). Route `/v1/...` khớp [cloud-core.v1](../../../contracts/openapi/cloud-core.v1.openapi.json) và [cloud-admin.v1](../../../contracts/openapi/cloud-admin.v1.openapi.json).
    - Tooling: Pint, PHPStan level 8 (Larastan), feature test trên SQLite in-memory. Chạy bằng `composer check`, CI `core-api`.
- **Contract mới** (thêm trước khi code):
    - `user-login-request`, `user-token-response`, `user-token-refresh-request`, `activation-code-response`, `device-list-response`, kèm fixture.
    - OpenAPI `cloud-admin.v1`.
    - Mã lỗi `invalid_credentials` và `device_not_found`. Thêm giá trị enum là thay đổi tương thích; gate breaking-change đạt.
    - Validator TS/PHP và `contracts-ts` đã chạy lại.
- **Role → scope:** scope suy ra từ role, không do client khai.
    - admin: toàn quyền.
    - editor: `account.read`, `catalog.read`, `catalog.write` (không publish, không quản lý thiết bị).
    - streamer: `account.read`, `devices.manage`.
    - Device token chỉ có 3 scope `studio.*`.
- **Token:**
    - Chuỗi ngẫu nhiên 256 bit, DB chỉ lưu SHA-256. Access token: người dùng 15 phút, thiết bị 1 giờ. Refresh token: người dùng 30 ngày, thiết bị 90 ngày.
    - Refresh xoay vòng theo `family_id`. Dùng lại token đã xoay sẽ thu hồi cả family, ghi audit `refresh_token_reused`, và việc thu hồi được commit trước khi trả lỗi.
    - Refresh của thiết bị kiểm tra `device_id` và trạng thái revoke **trước** khi xoay vòng.
- **Device:**
    - Activation code `XXXX-XXXX`, dùng một lần, hết hạn sau 10 phút, chỉ lưu hash.
    - Studio cũ hơn `CORE_MINIMUM_STUDIO_VERSION` bị từ chối, và code không bị tiêu.
    - Thu hồi thiết bị là idempotent, thu hồi mọi token của thiết bị. Middleware từ chối thiết bị đã revoke (`device_revoked`) kể cả khi token còn hạn.
- **Đăng nhập:**
    - Sai email hay sai mật khẩu đều trả `invalid_credentials`, vẫn chạy một lần so khớp hash khi email không tồn tại.
    - Rate limit: đăng nhập 5/phút theo email + IP; activate 10/phút, refresh 30/phút, tạo code 10/phút theo IP.
    - Audit không chứa email/IP thô (chỉ HMAC fingerprint).
- **Lỗi:** mọi lỗi API trả `cloud-api-error` với `request_id` (cũng nằm ở header `X-Request-Id`). Lỗi ngoài dự kiến trả `internal_error`, không lộ chi tiết.
- **Nghiệm thu:** 26 feature test, response kiểm bằng schema contract.
    - "Device revoked không sync mới được": route giả lập sync trả `device_revoked`/`invalid_token`, refresh trả `device_revoked`.
    - "Least privilege": editor bị `insufficient_scope` khi quản lý thiết bị; device token không gọi được API tài khoản.
- **Admin đầu tiên:** `php artisan core:create-admin` (bổ sung cho 16.03). Chỉ người có quyền chạy lệnh trên máy chủ mới tạo được; mật khẩu nhập qua prompt ẩn, tài khoản và audit ghi cùng transaction, không nâng quyền tài khoản đã có.
- **Đặt lại mật khẩu:** `php artisan core:reset-password`, cùng cách hỏi mật khẩu với lệnh tạo admin. Đổi mật khẩu, thu hồi mọi token người dùng và audit nằm trong một transaction. Thiết bị Studio không bị thu hồi; lệnh báo số thiết bị còn hoạt động.
- **Lưu ý môi trường:** PHP trên máy chưa bật `pdo_sqlite`/`pdo_pgsql`. Có thể bật theo từng lệnh bằng `PHP_INI_SCAN_DIR=dev` (`dev/php-extensions.ini`), không sửa `php.ini`.

## Tài liệu liên quan

- [Cloud Core API plan](../PLAN.md)
- [PHP/Laravel standards](../../../docs/standards/PHP_LARAVEL.md)
- [Studio settings/secrets](../../../apps/studio/plans/04-settings-secrets.md)
