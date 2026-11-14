# Module plan: Connector Core

## Mục tiêu

Interface chung để Game Engine không phụ thuộc API của nền tảng cụ thể.

## Work packages

### 04.01 — Connector trait

- [x] connect/disconnect/health/subscribe/resume.
- [x] Capability flags comment/gift/follow/share.
- [x] Stable connector error codes.

### 04.02 — Normalization pipeline

- [x] Raw event → PlatformEvent.
- [x] Identity mapping.
- [x] Timestamp mapping.
- [x] Payload size limits.

### 04.03 — Reliability

- [x] Backoff/reconnect contract.
- [x] Cursor/checkpoint.
- [x] Dedup responsibility boundary.
- [x] Fixture conformance suite.

## Nghiệm thu

- Mock connector thay thế được connector thật mà Engine không đổi code.
- Mọi connector chạy cùng conformance tests.

## Kết quả

Crate `live-quiz-connector-core`. Phụ thuộc `live-quiz-domain`, `serde` và `serde_json` (cho `extensions`); không có I/O, không đọc đồng hồ. 45 test: 14 unit + 31 integration.

- **04.01:**
    - Trait `PlatformConnector`: `platform`, `capabilities`, `health`, `connect(live, resume_from)`, `next_batch`, `disconnect`. Dùng async fn trong trait, không phụ thuộc runtime.
    - Pull model (`next_batch`) thay cho `subscribe(handler)` để có backpressure tự nhiên. Resume = `connect` với cursor đã commit.
    - `ConnectorCapabilities`: comment, gift, like, follow, share, join, subscription, avatar, platform timestamp, resume.
    - `ConnectorErrorCode`: 12 code snake_case ổn định, mỗi code có `is_retryable` và health tương ứng. Credential do adapter tự lấy từ vault, không đi qua trait.
- **04.02:**
    - `PlatformEvent` v1 kiểm tra mọi invariant của schema. Round-trip đủ 12 fixture valid và từ chối đủ 19 fixture invalid, nên Rust cũng là một validator của schema này.
    - `normalize_event(InboundEvent, ReceiveStamp)`:
        - `platform_user_id` là định danh duy nhất.
        - `local_received_at` (monotonic) do runtime đóng dấu khi nhận. `occurred_at` và `platform_created_at` chỉ để audit.
        - Comment không bao giờ bị trim/cắt; quá 500 ký tự hoặc rỗng thì loại event.
        - Display name, tên quà, tier quá dài thì cắt. Avatar, timestamp, extensions sai định dạng thì bỏ.
        - Mọi điều chỉnh được ghi vào `Adjustment` để làm metrics.
        - Event ngoài capability đã khai bị loại (`undeclared_capability`).
- **04.03:**
    - `BackoffPolicy`: mặc định 0,5 → 30 giây, ×2, jitter 20%. Mẫu jitter do adapter truyền vào.
    - `ReconnectSupervisor`: tôn trọng `retry_after` của nền tảng. Dừng ở lỗi credential hoặc live đã kết thúc.
    - `CursorCheckpoint`: chỉ commit cursor sau khi Engine đã nhận bền vững lô event.
- **Ranh giới dedup:** connector đảm bảo at-least-once và `event_id` ổn định. Engine là nơi duy nhất dedup theo `(platform, event_id)` (03.04).
- **Conformance suite** (`conformance`), mỗi connector chạy trong test của mình:
    - `check_stream`: normalize được, ID ổn định, có cursor.
    - `check_resume`: không mất event sau resume.
    - `check_deterministic_mapping`.
- **Nghiệm thu:**
    - Consumer generic `consume<C: PlatformConnector>` (cách Engine sẽ dùng) chạy với mock connector. Nó reconnect từ cursor đã commit và nhận đúng các lô như khi không lỗi.
    - Suite phát hiện được các connector cố tình sai.
- **Thứ tự thực hiện:** module này làm trước 02/03 vì 02 bị chặn bởi toolchain C. Mọi dependency (Contracts, Domain) đã có.

## Tài liệu liên quan

- [Chỉ mục triển khai](../../IMPLEMENTATION_INDEX.md)
- [Module dependencies](../../docs/architecture/MODULE_DEPENDENCIES.md)
- [Contract rules](../../docs/architecture/CONTRACT_RULES.md)
- [Functional flows](../../docs/architecture/FUNCTIONAL_FLOWS.md)
