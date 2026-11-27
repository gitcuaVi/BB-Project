# Module plan: Kiểm thử hệ thống

## Work packages

### 15.01 — Contract tests

- [x] Rust/TS/PHP cùng validate fixtures.
- [x] Backward compatibility tests.
- [x] Connector conformance suite.

15.01 hoàn tất (rà soát 2026-11-21): fixture được validate bởi Ajv trong `contracts/tests`, `contracts/validators/php` và `contracts/validators/rust` (CI `contracts`/`rust`); `contracts/tools/check-breaking-changes.ts` chặn breaking change của schema đã phát hành; conformance suite nằm tại `crates/connector-core/src/conformance.rs` (connector-core 04).

### 15.02 — Integration tests

- [x] Simulator → Engine → Overlay production, có người thắng và điểm sau khi tải lại. [15.02c](./plans/06-simulator-overlay.md)
- [x] Engine → Voice → Overlay audio ACK trên Chromium headless, gồm replay và tải lại trang. [15.02a](./plans/02-browser-voice.md)
- [x] OBS Browser Source 1080×1920 và 720×1280 nhận hình và audio trên mixer, Engine nhận ACK cho clip đầu và replay. [15.02b](./plans/03-obs-browser-source.md)
- [x] Connector reconnect phát lại lô chưa commit cursor, không tính trùng điểm. [15.02d](./plans/07-connector-reconnect.md)
- [ ] Cloud sync interrupted → old package preserved. Đã kiểm phía Core API và verifier tham chiếu. Còn lượt Studio với cache local và phiên đã pin. [15.02e](./plans/09-cloud-interruption.md)

### 15.03 — Load/endurance tests

- [x] 100 events/giây trong 60 giây. [15.03b](./plans/05-simulator-load.md)
- [x] Burst 1.000 comment/2 giây. [15.03b](./plans/05-simulator-load.md)
- [x] 10.000 users/session mô phỏng. [15.03b](./plans/05-simulator-load.md)
- [x] Overlay soak 4 giờ trong OBS, đạt 241 lần kiểm. [15.03a](./plans/04-obs-soak.md)

### 15.04 — Security/recovery tests

- [x] HTML/script trong username/comment hiển thị dưới dạng text. [15.04](./plans/08-security-recovery.md)
- [x] Invalid token/origin/schema bị từ chối. [15.04](./plans/08-security-recovery.md)
- [x] Crash giữa transaction/voice/round được kiểm qua subprocess và reopen. [15.04](./plans/08-security-recovery.md)
- [x] Secret scanning và log redaction ở Local API và Engine ingestion. [15.04](./plans/08-security-recovery.md)

## Nghiệm thu

- P95 xử lý nội bộ đạt mục tiêu trên máy benchmark.
- Không mất/nhân đôi điểm trong kịch bản reconnect/replay.
- Không còn lỗi security nghiêm trọng mở.

## Tài liệu liên quan

- [Testing standards](../docs/standards/TESTING.md)
- [Functional flows](../docs/architecture/FUNCTIONAL_FLOWS.md)
- [Contract rules](../docs/architecture/CONTRACT_RULES.md)
- [Troubleshooting map](../docs/operations/TROUBLESHOOTING_MAP.md)
