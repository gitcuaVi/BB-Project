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

`init.ps1` build image, tạo secret ngẫu nhiên trong `infrastructure/local/.env` (không commit), chạy PostgreSQL, Core API, scheduler, Caddy (HTTPS) và [sao lưu mỗi ngày](./CLOUD_BACKUP.md#sao-lưu-tự-động-mỗi-ngày), rồi nạp hai tài khoản mẫu `admin@example.test` và `streamer@example.test`. Chạy lại không làm mất dữ liệu hay đổi secret. Sau khi khởi động lại máy hoặc Docker Desktop, Cloud tự chạy lại (trừ khi bạn đã `down`); bản dựng trước ngày 2026-12-22 cần chạy lại `init.ps1` một lần để PostgreSQL cũng tự bật.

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
| `LIVE_QUIZ_CLOUD_DEV_CA` | chạy | Chứng chỉ gốc của Caddy local. Chỉ bản debug đọc biến này; bản chính thức xem [mục 5](#5-cài-studio-bản-chính-thức) |

Lấy mã kích hoạt (dùng một lần) rồi nhập trong Studio:

```powershell
pwsh infrastructure\local\new-activation-code.ps1
```

## 3. Nhập câu hỏi của bạn

1. Chép `services\core-api\resources\question-import-template.csv` ra chỗ khác, mở bằng Excel, thay các câu mẫu bằng câu của bạn.
2. Lưu bằng **CSV UTF-8 (Comma delimited)**. Loại "CSV" thường làm hỏng dấu tiếng Việt và sẽ bị từ chối.
3. Nhập vào Cloud local:

    ```powershell
    pwsh infrastructure\local\import-questions.ps1 D:\cau-hoi.csv 'Tên bộ câu hỏi'
    ```

4. Trong Studio bấm **Đồng bộ catalog**, tải bộ rồi chọn bộ đó.

| Cột | Cách điền | Bỏ trống |
|---|---|---|
| Câu hỏi | Tối đa 300 ký tự, không trùng nhau trong một file | Bắt buộc |
| Đáp án | Chữ người xem phải gõ, số, hoặc A/B/C/D với câu trắc nghiệm | Bắt buộc |
| Gợi ý | Chỉ cho đáp án chữ: mỗi ký tự một ô, ô ẩn là `_`, ví dụ `L_G____` | Không có gợi ý |
| Loại | `chữ`, `trắc nghiệm`, `số` | `trắc nghiệm` nếu có lựa chọn, còn lại là `chữ` |
| A, B, C, D | Các lựa chọn của câu trắc nghiệm, ít nhất hai | |
| Giây | 3 đến 120 | 10 |
| Điểm | 1 đến 10000 | 100 |
| Độ khó | `dễ`, `thường`, `khó` | `thường` |
| Chủ đề, Giải thích | Tối đa 80 và 300 ký tự | Không có |
| Bật | `có`, `không` | `có` |

Muốn sửa bộ, sửa file rồi chạy lại với cùng tên bộ. Script dừng nếu file thiếu câu đang có trong bộ; thêm `-DeleteMissing` để xóa các câu đó. `-DryRun` chỉ kiểm file, `-Category 'Tên nhóm'` đặt nhóm. File có lỗi thì script báo từng dòng và không đổi gì. Chưa nhập được câu hỏi có ảnh.

## 4. Kiểm nhanh không cần mở Studio

Test này dùng đúng client Cloud của Studio: kích hoạt, làm mới token, đồng bộ catalog, tải và kiểm chữ ký bộ câu hỏi.

```powershell
$env:LIVE_QUIZ_LOCAL_ACTIVATION_CODE = pwsh infrastructure\local\new-activation-code.ps1
cargo test -p live-quiz-studio-runtime --test local_cloud -- --ignored
```

## 5. Cài Studio bản chính thức

Bản này mở từ Start menu và nối thẳng vào Cloud local, không cần đặt biến môi trường. Cần Node.js và Rust như bản debug, và Cloud local đã dựng ít nhất một lần.

```powershell
pwsh infrastructure\release\build-installer.ps1 -LocalCloud
```

Chạy installer mà script in ra ở cuối. Installer chưa ký số nên Windows có thể cảnh báo.

- Muốn đọc chat YouTube thì đặt `LQS_YOUTUBE_CLIENT_ID` và `LQS_YOUTUBE_CLIENT_SECRET` trước khi build, vì bản chính thức không đọc hai biến này lúc chạy.
- Địa chỉ, chứng chỉ và khóa của Cloud local nằm sẵn trong bản build. Đổi cổng, xóa `.env` hoặc xóa volume `caddy-data` thì phải build và cài lại.
- Bản debug và bản chính thức dùng chung dữ liệu và thiết bị đã kích hoạt trên máy này.
- Đóng cửa sổ không thoát Studio. Windows thường giấu biểu tượng của nó sau mũi tên **^** cạnh đồng hồ; bấm chuột phải vào đó để chọn **Thoát Studio**.
- Chơi thử không cần YouTube: thoát Studio rồi chạy `& "$env:LOCALAPPDATA\Live Quiz Studio\live-quiz-studio.exe" --simulator`. Hồ sơ Simulator dùng chung kích hoạt nhưng phải tải và chọn bộ câu hỏi riêng. Khi không có OBS phát tiếng, mỗi vòng chờ giọng đọc tối đa 15 giây; bấm **Hủy giọng đọc** để đi tiếp ngay.
- Không gửi bản này cho người khác: Cloud của nó chỉ có trên máy bạn.

## Quên mật khẩu tài khoản

```powershell
docker compose -f infrastructure\local\compose.yaml exec core-api php artisan core:reset-password ten@example.com
```

Dùng cho tài khoản bạn tự tạo. Đừng đổi mật khẩu của `admin@example.test` và `streamer@example.test`: `publish-sample-pack.ps1` và `new-activation-code.ps1` đăng nhập bằng mật khẩu mẫu của hai tài khoản này.

## Xem log

```powershell
docker compose -f infrastructure\local\compose.yaml logs -f core-api
```

Mỗi dòng là JSON. Lấy `request_id` trong body lỗi hoặc header `X-Request-Id` để tìm đúng dòng log ứng dụng (`extra.request_id`) và dòng access. Access log không có IP, query string hay token.

## Dừng và xóa

- Dừng, giữ dữ liệu: `docker compose -f infrastructure\local\compose.yaml down`
- Xóa hết dữ liệu Cloud local: thêm `--volumes`, rồi xóa `infrastructure/local/.env`. Các bản sao lưu vẫn còn. Studio đã kích hoạt với Cloud cũ phải kích hoạt lại.

## Khi gặp lỗi

- Studio không kết nối được Cloud: kiểm `LIVE_QUIZ_CLOUD_DEV_CA` trỏ tới file còn tồn tại (bản debug), hoặc bản chính thức được build với `-LocalCloud` sau lần tạo CA gần nhất. Xóa volume `caddy-data` sẽ tạo CA mới, chạy lại `init.ps1` để xuất lại.
- `package_keys_unconfigured` hoặc `package_verification_failed`: `LIVE_QUIZ_PACKAGE_TRUSTED_KEYS` chưa đặt lúc build, hoặc `.env` đã tạo lại với khóa khác. Build lại Studio.
- Studio báo cần cập nhật khi kích hoạt hoặc tải bộ câu hỏi: Cloud local dựng trước ngày 2026-12-22 đòi Studio từ 1.0.0, trong khi Studio hiện là 0.1.0. Chạy lại `init.ps1`, rồi phát hành lại từng bộ (`publish-sample-pack.ps1` hoặc `import-questions.ps1` với đúng file và tên cũ).
- `init.ps1` báo còn volume nhưng thiếu `.env`: mật khẩu PostgreSQL nằm trong `.env` cũ. Khôi phục file đó, hoặc xóa volume nếu không cần dữ liệu.

## Tài liệu liên quan

- [Chạy Studio ở local](./LOCAL_RUN.md)
- [Core API](../../services/core-api/README.md)
- [Cloud deployment](../../infrastructure/plans/03-cloud-deployment.md)
- [Bản đồ xử lý sự cố](./TROUBLESHOOTING_MAP.md)
