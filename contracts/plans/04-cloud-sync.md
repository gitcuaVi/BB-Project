# 00.04 — Cloud Sync Contract

## Phạm vi

Manifest đồng bộ game pack, asset, checksum, chữ ký và session summary.

## Công việc

- [ ] Định nghĩa package manifest và semantic version.
- [ ] Định nghĩa sync cursor và changed/deleted items.
- [ ] Định nghĩa checksum/signature metadata.
- [ ] Định nghĩa upload session summary idempotent.
- [ ] Viết OpenAPI cho auth, manifest, download và summary.

## Nghiệm thu

- Sync bị ngắt có thể tiếp tục.
- Package sai checksum bị từ chối trước khi activate.

## Tài liệu liên quan

- [Contracts plan](../PLAN.md)
- [Cloud Core API plan](../../services/core-api/PLAN.md)
- [Contract rules](../../docs/architecture/CONTRACT_RULES.md)
