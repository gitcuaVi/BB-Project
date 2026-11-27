# 08.02f — Đưa gói đã xác minh vào cache SQLite

- [x] Chỉ ghi sau khi manifest, chữ ký, file và câu hỏi đều hợp lệ.
- [x] Ghi manifest gốc, câu hỏi và tài nguyên cùng một transaction. Retry cùng bản là no-op.
- [x] Kiểm Engine đọc bản đã cache sau khi reopen, SQLite rollback khi lỗi và không kích hoạt lại bản đã thu hồi.

Studio gọi bộ xác minh trên snapshot byte bất biến rồi chuyển dữ liệu gói cho adapter SQLite. Migration 7 thêm bảng tài nguyên theo `(package_id, asset_id)`. SQLite ghi cả gói trong transaction IMMEDIATE. Phiên bản đã có giữ tính bất biến và trạng thái vòng đời.

Hai test tích hợp dùng gói fixture ký Ed25519 và file SQLite thật. Test kiểm byte manifest và tài nguyên sau khi reopen, giả lập lỗi ở lệnh ghi tài nguyên và thử ghi lại bản đã thu hồi. Downgrade rồi nâng cấp lại migration 7 buộc phục hồi tài nguyên từ gói cùng manifest trước khi Engine có thể chọn bản đó.

Tải từ Cloud, tiếp tục tải bằng Range, entitlement và chọn phiên bản trong cửa sổ Studio được triển khai ở các bước đồng bộ tiếp theo.

## Tài liệu liên quan

- [08.02 — Onboarding và preflight](./02-onboarding.md)
- [08.02e — Xác minh content package](./02e-package-verification.md)
- [SQLite Repository adapters](../../../crates/persistence-sqlite/plans/02-repository-adapters.md)
- [ADR 0035 — Cache nguyên tử cho content package](../../../docs/decisions/0035-verified-package-cache.md)
