# Module plan: Cloud Core API

## Mục tiêu

Laravel control plane quản lý tài khoản, thiết bị, kho nội dung, publish/version, đồng bộ và báo cáo.

## Work packages

1. [x] [Identity và devices](./plans/01-identity-devices.md)
2. [x] [Catalog và authoring](./plans/02-catalog-authoring.md)
3. [x] [Publish/version](./plans/03-publishing.md)
4. [x] [Studio sync](./plans/04-studio-sync.md)
5. [x] [Session summaries](./plans/05-session-summary.md)
6. [x] [Entitlements](./plans/06-entitlements.md)
7. [x] [Nhập câu hỏi từ CSV](./plans/07-question-import.md)

## Tiêu chí hoàn thành module

- [x] API theo OpenAPI contract (schema responses và đối chiếu toàn bộ operation/route).
- [x] Mọi publish/action nhạy cảm có audit log.
- [x] Content package có checksum và chữ ký.
- [x] Cloud outage không dừng local game đã tải (kiểm bằng reference consumer và scenario chung; end-to-end Studio thuộc module 08/15).

## Kiểm chứng

- `composer check`: 178 test, Pint và PHPStan level 8 đạt.
- Test database dùng SQLite in-memory, gồm rollback/reapply migration entitlement; CI chạy lại cả bộ trên PostgreSQL 17. Client Cloud của Studio đã chạy với Core API thật ở [Cloud local](../../infrastructure/plans/03-cloud-deployment.md). Kiểm thử nhiều request đồng thời trên PostgreSQL còn thuộc kiểm thử hệ thống.
- Contracts: 856 test, validator PHP khớp 305 fixture trên 39 schema. SDK TypeScript: 83 test, generated types đồng bộ; không có breaking change.

## Tài liệu liên quan

- [PHP/Laravel standards](../../docs/standards/PHP_LARAVEL.md)
- [Cloud Sync contract](../../contracts/plans/04-cloud-sync.md)
- [Contract rules](../../docs/architecture/CONTRACT_RULES.md)
- [Module dependencies](../../docs/architecture/MODULE_DEPENDENCIES.md)
