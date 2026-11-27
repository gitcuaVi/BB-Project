# 08.02e — Xác minh content package

- [x] Xác minh manifest và file đã tải theo đúng 10 bước của Cloud Sync v1, trả reason ổn định.
- [x] Parse manifest và nội dung câu hỏi bằng kiểu Rust có ràng buộc tương đương schema.
- [x] Chạy đủ scenario `package-verification` và fixture manifest/content hợp lệ, không hợp lệ.

Runtime nhận sync change `package_published`, byte manifest và byte từng file đã tải. Kết quả là package đã xác minh (manifest đã parse và danh sách `Question` của Domain), hoặc lý do từ chối đầu tiên theo bảng trong [contracts README](../../../contracts/README.md#cloud-sync-v1). Khi bị từ chối thì không có gì được activate.

Chữ ký là Ed25519 trên JCS (RFC 8785) của manifest bỏ `signature`. Manifest chỉ có số nguyên, nên canonicalizer từ chối số thực. Public key do caller truyền vào theo `key_id`. Danh sách khóa production đóng gói sẵn, việc gọi `/v1/sync/changes`, tải file có resume và ghi cache SQLite thuộc work package đồng bộ tiếp theo.

Kết quả trên Windows 10, Rust 1.100 MSVC: 13 test trong `package_verification`.
- 11/11 scenario cho đúng quyết định và reason. Chữ ký của scenario hợp lệ xác minh được, nên JCS của Rust khớp byte với bản TypeScript đã ký fixture.
- Fixture `content-package-manifest` (3 hợp lệ, 13 không hợp lệ) và `game-pack-content` (4 hợp lệ, 11 không hợp lệ) cho cùng kết quả như schema.
- Test riêng cho manifest thừa byte (`manifest_size_mismatch`), `null` ở field tùy chọn, public key sai độ dài, thứ tự key UTF-16, escape chuỗi và số thực bị từ chối.

Quyết định dependency và canonicalization ghi tại [ADR 0034](../../../docs/decisions/0034-studio-package-verification.md).

## Tài liệu liên quan

- [08.02 — Onboarding và preflight](./02-onboarding.md)
- [Cloud Sync contract](../../../contracts/plans/04-cloud-sync.md)
- [Reference verifier TypeScript](../../../contracts/tests/package-verification-rules.ts)
- [Studio sync phía Core API](../../../services/core-api/plans/04-studio-sync.md)
