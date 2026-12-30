# 16.01a — Secret scanning và dependency audit

- [x] Quét lịch sử Git ở mỗi push và pull request. Dùng chế độ redact của scanner cho đầu ra CI.
- [x] Audit các lockfile Rust, npm và Composer đã commit.
- [x] Kiểm cú pháp workflow và chạy baseline audit cục bộ.

Workflow `.github/workflows/security.yml` dùng quyền đọc repository. Gitleaks chạy trong container ghim digest với checkout chỉ đọc và output `--redact=100`. Cargo Audit dùng binary 0.22.2 xác minh SHA-256 theo release và kiểm riêng lockfile workspace cùng lockfile Tauri. Hai matrix npm và Composer kiểm từng thư mục khóa độc lập. Kiểm log redaction của ứng dụng thuộc bài [15.04](../../tests/plans/08-security-recovery.md).

Baseline ngày 2026-11-26. `actionlint` đạt và scan lịch sử Git sạch sau khi xác minh 11 cảnh báo trỏ tới khóa công khai Ed25519 của fixture. `.gitleaksignore` giữ fingerprint của đúng các dòng lịch sử đó.

- Rust cập nhật `url` 2.5.9 và `libsqlite3-sys` 0.39.1 qua `rusqlite` 0.41.1. RustSec audit sạch. [RUSTSEC-2026-0592](https://rustsec.org/advisories/RUSTSEC-2026-0592) · [ADR 0030](../../docs/decisions/0030-patched-bundled-sqlite.md)
- npm cập nhật Ajv 8.20.0 cho Contracts và SDK, `typescript-eslint` 8.74.0 cho Overlay. Cả ba audit trả 0 lỗ hổng. Contracts đạt 1.003 test, SDK đạt 96 test và kiểm generated drift, Overlay đạt 131 test và build production.
- Composer cập nhật các package Symfony liên quan trong Core API lên 7.4.24. Hai audit Composer sạch. Pint, PHPStan và 116 bài Core API đạt.

Cập nhật ngày 2026-12-28:

- Core API nâng `nesbot/carbon` 3.16.1 lên 3.17.0 vì [GHSA-5cvh-686p-h46c](https://github.com/advisories/GHSA-5cvh-686p-h46c) và [GHSA-3hfg-7jjg-93f8](https://github.com/advisories/GHSA-3hfg-7jjg-93f8). Composer audit sạch, Pint, PHPStan và 178 bài Core API đạt.
- Audit cả hai lockfile Rust không có ngoại lệ. Từ 2026-12-28 đến 2026-12-30, lockfile Studio từng bỏ qua riêng [RUSTSEC-2026-0724](https://rustsec.org/advisories/RUSTSEC-2026-0724) của `zbus` 5.19.0; bản 5.19.2 đã vá nên ngoại lệ được gỡ.

Cập nhật `apps/overlay/package-lock.json` bằng npm 11.21.3 trở lên. npm 11.6.1 bỏ hai mục tùy chọn `@emnapi/core` và `@emnapi/runtime` khỏi lockfile, khiến `npm ci` trên CI báo lockfile không khớp `package.json`.

## Tài liệu liên quan

- [Kế hoạch hạ tầng](../PLAN.md)
- [Gitleaks](https://github.com/gitleaks/gitleaks/tree/v8.30.1)
- [RustSec Cargo Audit](https://github.com/rustsec/rustsec/tree/main/cargo-audit)
- [npm audit](https://docs.npmjs.com/cli/commands/npm-audit/)
- [Composer audit](https://getcomposer.org/doc/03-cli.md#audit)
