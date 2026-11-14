# Module plan: Hạ tầng và phát hành

## Work packages

### 16.01 — CI

- [ ] Rust fmt/clippy/test.
- [ ] TypeScript lint/type-check/test/build.
- [ ] PHP lint/static analysis/test.
- [ ] Schema và generated-code drift checks.
- [ ] Secret scanning và dependency audit.

### 16.02 — Windows release

- [ ] Tauri production build.
- [ ] Code signing.
- [ ] Installer/uninstaller.
- [ ] Auto-update manifest có chữ ký.
- [ ] Rollback channel.

### 16.03 — Cloud deployment

- [ ] Container cho Laravel worker/web.
- [ ] PostgreSQL backup/restore.
- [ ] S3 lifecycle và CDN.
- [ ] TLS, secrets và environment separation.

### 16.04 — Observability/runbooks

- [ ] Structured logs và correlation ID.
- [ ] Metrics/error tracking.
- [ ] Runbook cloud, connector và OpenAI outage.
- [ ] Support bundle parser.

## Nghiệm thu

- Có thể tái tạo release từ tag.
- Installer và update đều xác minh chữ ký.
- Backup restore được diễn tập.

## Tài liệu liên quan

- [Coding standards](../docs/standards/CODING_STANDARDS.md)
- [Testing standards](../docs/standards/TESTING.md)
- [Troubleshooting map](../docs/operations/TROUBLESHOOTING_MAP.md)
- [Chỉ mục triển khai](../IMPLEMENTATION_INDEX.md)
