# Module plan: Hạ tầng và phát hành

## Work packages

### 16.01 — CI

- [x] Rust fmt/clippy/test.
- [x] TypeScript lint/type-check/test/build.
- [x] PHP lint/static analysis/test.
- [x] Schema và generated-code drift checks.
- [x] Secret scanning và dependency audit. [16.01a](./plans/01-ci-security.md)

16.01 đã triển khai workflow (rà soát 2026-11-26):

- `.github/workflows/rust.yml`: `cargo fmt --check`, `clippy -D warnings`, `cargo test --workspace --locked` và Rust contract validator.
- Bổ sung job `windows-voice` (10.05, 2026-11-25): Clippy và Voice Runtime tests trên Windows, gồm System.Speech thật, UTF-8 stdin, giới hạn PCM và hủy child khi timeout.
- `.github/workflows/overlay.yml`: `npm run check` (typecheck, ESLint, Vitest, Vite build); `contracts-ts.yml` chạy typecheck/test/drift.
- `.github/workflows/core-api.yml`: `composer check` (Pint, PHPStan level 8, feature tests).
- Drift: `contracts-ts` `check:generated` và breaking-change gate `check:compat` trong `contracts.yml`.
- `.github/workflows/security.yml`: Gitleaks quét lịch sử Git với redaction và audit các lockfile Rust, Tauri, npm và Composer. [Baseline 16.01a](./plans/01-ci-security.md)

### 16.02 — Windows release

- [x] Tauri production build. [16.02a](./plans/02-windows-release.md)
- [ ] Code signing.
- [ ] Installer/uninstaller: đã build NSIS chưa ký; chưa cài, nâng cấp và gỡ thử trên máy sạch.
- [ ] Auto-update manifest có chữ ký.
- [ ] Rollback channel.

### 16.03 — Cloud deployment

- [x] Container cho Laravel worker/web. [16.03a](./plans/03-cloud-deployment.md)
- [x] PostgreSQL backup/restore. [16.03b](./plans/03-cloud-deployment.md)
- [ ] S3 lifecycle và CDN.
- [ ] TLS, secrets và environment separation.

### 16.04 — Observability/runbooks

- [x] Structured logs và correlation ID: Core API ghi JSON, `request_id` nối body lỗi, log ứng dụng và access log. Studio có `studio.log` riêng, chưa gắn `request_id` của Cloud.
- [ ] Metrics/error tracking.
- [x] Runbook cloud, connector và OpenAI outage. [Runbook](../docs/operations/RUNBOOKS.md); phần OpenAI cập nhật lại khi 10.03 xong.
- [ ] Support bundle parser. Studio đã xuất gói dạng JSON đọc trực tiếp được ([08.06](../apps/studio/plans/05-support-bundle.md)); chỉ làm parser khi số gói cần xử lý đủ nhiều.

## Nghiệm thu

- Có thể tái tạo release từ tag.
- Installer và update đều xác minh chữ ký.
- Backup restore được diễn tập.

## Tài liệu liên quan

- [Coding standards](../docs/standards/CODING_STANDARDS.md)
- [Testing standards](../docs/standards/TESTING.md)
- [Troubleshooting map](../docs/operations/TROUBLESHOOTING_MAP.md)
- [Chỉ mục triển khai](../IMPLEMENTATION_INDEX.md)
