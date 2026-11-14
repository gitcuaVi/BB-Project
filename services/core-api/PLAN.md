# Module plan: Cloud Core API

## Mục tiêu

Laravel control plane quản lý tài khoản, thiết bị, kho nội dung, publish/version, đồng bộ và báo cáo.

## Work packages

1. [Identity và devices](./plans/01-identity-devices.md)
2. [Catalog và authoring](./plans/02-catalog-authoring.md)
3. [Publish/version](./plans/03-publishing.md)
4. [Studio sync](./plans/04-studio-sync.md)
5. [Session summaries](./plans/05-session-summary.md)
6. [Entitlements](./plans/06-entitlements.md)

## Tiêu chí hoàn thành module

- API theo OpenAPI contract.
- Mọi publish/action nhạy cảm có audit log.
- Content package có checksum và chữ ký.
- Cloud outage không dừng local game đã tải.

## Tài liệu liên quan

- [PHP/Laravel standards](../../docs/standards/PHP_LARAVEL.md)
- [Cloud Sync contract](../../contracts/plans/04-cloud-sync.md)
- [Contract rules](../../docs/architecture/CONTRACT_RULES.md)
- [Module dependencies](../../docs/architecture/MODULE_DEPENDENCIES.md)
