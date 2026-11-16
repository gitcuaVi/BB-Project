# 00.04 — Cloud Sync Contract

## Phạm vi

Manifest đồng bộ game pack, asset, checksum, chữ ký và session summary.

## Công việc

- [x] Định nghĩa package manifest và semantic version.
- [x] Định nghĩa sync cursor và changed/deleted items.
- [x] Định nghĩa checksum/signature metadata.
- [x] Định nghĩa upload session summary idempotent.
- [x] Viết OpenAPI cho auth, manifest, download và summary.

## Nghiệm thu

- Sync bị ngắt có thể tiếp tục.
- Package sai checksum bị từ chối trước khi activate.

Ở cấp contract: scenario `catalog-sync/resume-after-interrupted-page` chứng minh cursor chỉ tiến khi commit, nên tải lại trang bị ngắt cho cùng catalog. Download file resume bằng `Range`/`If-Range`, và `package-verification/interrupted-download-rejected` chứng minh file thiếu byte không được activate. Các scenario `tampered-file-rejected`, `manifest-modified-after-sync-rejected` và `forged-manifest-signature-rejected` chứng minh sai checksum/chữ ký bị từ chối trước khi activate. Việc ghi transaction thật được nghiệm thu tại [02.03](../../crates/persistence-sqlite/PLAN.md) và [12.04](../../services/core-api/plans/04-studio-sync.md) bằng cùng scenario fixtures.

## Kết quả

- OpenAPI: [cloud-core.v1.openapi.json](../openapi/cloud-core.v1.openapi.json), gồm 7 operation: activate, refresh, revoke, sync changes, manifest, file download và session summary.
- Schema: `content-package-manifest`, `game-pack-content`, `sync-changes`, `session-summary`, `session-summary-receipt`, `device-activation-request`, `token-refresh-request`, `device-token-response`, `cloud-api-error`; shared [cloud-vocabulary.v1](../json-schema/shared/cloud-vocabulary.v1.schema.json).
- Fixtures (valid/invalid): manifest 3/12, content 4/10, sync-changes 3/8, session-summary 3/9, receipt 2/2, activation 1/5, refresh 1/3, token 2/5, error 6/5.
- Scenario: 2 `catalog-sync`, 11 `package-verification` (1 activate, 10 reject với reason xác định).
- Quy tắc, bảng error code ↔ HTTP status và thứ tự xác minh: [contracts README](../README.md#cloud-sync-v1).
- Quyết định:
    - Chữ ký là Ed25519 trên JCS (RFC 8785) của manifest bỏ `signature`. Public key đóng gói sẵn trong Studio, không tải từ Cloud.
    - File tải theo `sha256` (content-addressed).
    - Bỏ change `game_pack_removed`, vì nó không idempotent khi áp dụng lại trang. Gỡ game pack được biểu diễn bằng `package_revoked` cho từng version.
    - Idempotency key của summary là `session_id`. Summary không chứa PII.
    - Device auth dùng activation code + refresh token xoay vòng.
- Validator Rust/TypeScript/PHP đã khớp toàn bộ fixture hiện có, xem [Contracts plan](../PLAN.md). Generated types thuộc [13.01 contracts-ts](../../packages/PLAN.md).

## Tài liệu liên quan

- [Contracts plan](../PLAN.md)
- [Cloud Core API plan](../../services/core-api/PLAN.md)
- [Contract rules](../../docs/architecture/CONTRACT_RULES.md)
