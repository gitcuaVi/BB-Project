# 08.02o — Tải bộ câu hỏi Cloud trong Studio

- [x] Nối nút tải với native installer và bộ khóa công khai dành cho bản build Studio.
- [x] Dùng chung luồng xác thực thiết bị cho đồng bộ và tải gói. Tiếp tục tải khi token hết hạn hoặc lượt tải bị gián đoạn.
- [x] Hiển thị kết quả cài và cập nhật cả catalog lẫn danh sách cục bộ.
- [x] Kiểm tải hợp lệ, lỗi xác thực, cấu hình khóa và trạng thái giao diện.

Khi build Tauri, đặt `LIVE_QUIZ_PACKAGE_TRUSTED_KEYS` theo dạng `key-id=public_key_base64url`, phân tách các cặp bằng dấu phẩy. Dùng giá trị public key Ed25519 mà lệnh `php artisan core:package-signing-key <key_id>` xuất ra. Seed tiếp tục nằm trong secret manager của Cloud. Studio lấy địa chỉ Cloud từ `LIVE_QUIZ_CLOUD_ORIGIN` khi chạy. Bản build thiếu khóa vẫn duyệt được catalog và báo thiếu cấu hình khi bấm tải.

Kiểm bằng manifest đã ký trong fixture, HTTP loopback, Windows Credential Manager và test giao diện với IPC mô phỏng. Thử nghiệm loopback kiểm lỗi `token_expired` đúng origin, giữ phần file đã tải giữa hai lượt và cài thành công với credential mới. Lỗi 401 từ CDN vẫn được xử lý như lỗi tải.

## Tài liệu liên quan

- [08.02 — Onboarding và preflight](./02-onboarding.md)
- [08.02k — Cài gói qua bộ đệm tải trên đĩa](./02k-staged-package-install.md)
- [08.02n — Duyệt catalog Cloud](./02n-cloud-catalog-browser.md)
- [ADR 0043 — Khóa tin cậy cho bản build Studio](../../../docs/decisions/0043-studio-cloud-pack-install.md)
