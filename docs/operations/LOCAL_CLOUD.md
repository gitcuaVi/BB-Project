# Chạy Cloud ở local

Dành cho người phát triển muốn thử đường Cloud thật trên máy mình: kích hoạt Studio, xem catalog và tải bộ câu hỏi đã ký. Nếu chỉ cần chơi thử một vòng thì dùng [LOCAL_RUN.md](./LOCAL_RUN.md), không cần Cloud.

## Yêu cầu

- Docker Desktop, PowerShell 7.
- Cổng `8443` trống. Đổi cổng bằng dòng `CORE_HTTPS_PORT=<cổng>` trong `infrastructure/local/.env`.

## 1. Dựng Cloud

```powershell
pwsh infrastructure\local\init.ps1
pwsh infrastructure\local\publish-sample-pack.ps1
```

`init.ps1` build image, tạo secret ngẫu nhiên trong `infrastructure/local/.env` (không commit), chạy PostgreSQL, Core API, scheduler và Caddy (HTTPS), rồi nạp hai tài khoản mẫu `admin@example.test` và `streamer@example.test`. Chạy lại không làm mất dữ liệu hay đổi secret.

Cuối cùng script in ba biến môi trường cho Studio. Cổng chỉ mở ở `127.0.0.1` vì tài khoản mẫu dùng mật khẩu công khai trong repo; không đưa stack này ra mạng.

## 2. Mở Studio với Cloud local

Trong cùng một cửa sổ PowerShell, dán ba dòng `$env:…` mà `init.ps1` in ra, rồi:

```powershell
cargo build --manifest-path apps\studio\src-tauri\Cargo.toml
apps\studio\src-tauri\target\debug\live-quiz-studio.exe --simulator
```

| Biến | Lúc dùng | Tác dụng |
|---|---|---|
| `LIVE_QUIZ_PACKAGE_TRUSTED_KEYS` | build | Khóa công khai mà Studio tin khi kiểm bộ câu hỏi |
| `LIVE_QUIZ_CLOUD_ORIGIN` | chạy | Địa chỉ Cloud |
| `LIVE_QUIZ_CLOUD_DEV_CA` | chạy | Chứng chỉ gốc của Caddy local. Chỉ bản debug đọc biến này; bản release không có đoạn mã đó |

Lấy mã kích hoạt (dùng một lần) rồi nhập trong Studio:

```powershell
pwsh infrastructure\local\new-activation-code.ps1
```

## 3. Kiểm nhanh không cần mở Studio

Test này dùng đúng client Cloud của Studio: kích hoạt, làm mới token, đồng bộ catalog, tải và kiểm chữ ký bộ câu hỏi.

```powershell
$env:LIVE_QUIZ_LOCAL_ACTIVATION_CODE = pwsh infrastructure\local\new-activation-code.ps1
cargo test -p live-quiz-studio-runtime --test local_cloud -- --ignored
```

## Xem log

```powershell
docker compose -f infrastructure\local\compose.yaml logs -f core-api
```

Mỗi dòng là JSON. Lấy `request_id` trong body lỗi hoặc header `X-Request-Id` để tìm đúng dòng log ứng dụng (`extra.request_id`) và dòng access. Access log không có IP, query string hay token.

## Dừng và xóa

- Dừng, giữ dữ liệu: `docker compose -f infrastructure\local\compose.yaml down`
- Xóa hết dữ liệu Cloud local: thêm `--volumes`, rồi xóa `infrastructure/local/.env`. Studio đã kích hoạt với Cloud cũ phải kích hoạt lại.

## Khi gặp lỗi

- Studio không kết nối được Cloud: kiểm `LIVE_QUIZ_CLOUD_DEV_CA` trỏ tới file còn tồn tại và Studio là bản debug. Xóa volume `caddy-data` sẽ tạo CA mới, chạy lại `init.ps1` để xuất lại.
- `package_keys_unconfigured` hoặc `package_verification_failed`: `LIVE_QUIZ_PACKAGE_TRUSTED_KEYS` chưa đặt lúc build, hoặc `.env` đã tạo lại với khóa khác. Build lại Studio.
- `init.ps1` báo còn volume nhưng thiếu `.env`: mật khẩu PostgreSQL nằm trong `.env` cũ. Khôi phục file đó, hoặc xóa volume nếu không cần dữ liệu.

## Tài liệu liên quan

- [Chạy Studio ở local](./LOCAL_RUN.md)
- [Core API](../../services/core-api/README.md)
- [Cloud deployment](../../infrastructure/plans/03-cloud-deployment.md)
- [Bản đồ xử lý sự cố](./TROUBLESHOOTING_MAP.md)
