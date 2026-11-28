# 0043 — Studio cài gói Cloud với khóa công khai của bản build

## Bối cảnh

Cửa sổ Studio cần chạy native installer theo package ID trong catalog. Installer cần cặp token của thiết bị và khóa công khai do người phát hành Studio chọn.

## Quyết định

Người phát hành đưa danh sách khóa Ed25519 công khai vào bản build bằng `LIVE_QUIZ_PACKAGE_TRUSTED_KEYS`. Host kiểm định dạng và key ID trùng trước khi dùng bộ khóa. Lệnh `install_cloud_pack` chỉ mở cho cửa sổ chính và nhận package ID. Host lấy Cloud origin, bộ khóa và credential từ cấu hình native và Credential Manager. Installer tra metadata đã đồng bộ và kiểm chữ ký trước khi dùng manifest để tải file.

Đồng bộ catalog và tải gói dùng cùng cơ chế xoay vòng token. Khi endpoint tải trên đúng Cloud origin trả `token_expired`, host lưu credential mới rồi thử lại một lần. Installer tiếp tục từ file tạm đã có. CDN khác origin chỉ cung cấp dữ liệu gói.

## Hệ quả

WebView nhận trạng thái cài hoặc mã lỗi. Sau commit SQLite, cửa sổ làm mới danh sách Cloud và danh sách đã tải. Lỗi dọn tệp tạm được báo cùng kết quả cài đã thành công. Đổi danh sách public key cần bản build Studio mới.

## Tài liệu liên quan

- [08.02o — Tải bộ câu hỏi Cloud trong Studio](../../apps/studio/plans/02o-cloud-pack-download.md)
- [ADR 0039 — Bộ đệm tải gói Cloud](./0039-studio-package-staging.md)
- [ADR 0041 — Dấu xoay vòng token trong Credential Manager](./0041-studio-durable-device-token-rotation.md)
