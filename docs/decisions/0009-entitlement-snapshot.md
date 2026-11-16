# 0009 — Entitlement snapshot đã ký và offline grace

## Context

Studio chạy local-first: cloud không được nằm trên đường start phiên khi entitlement còn hợp lệ, và mất cloud ngắn không được cắt phiên đang live. Đồng thời entitlement phải là thứ server quyết định: client không được tự khai plan hay quyền, và người dùng không được sửa file local để mở khóa Pro.

## Decision

- Cloud phát **entitlement snapshot** cho từng device, ký Ed25519 trên JCS (RFC 8785), cùng thuật toán và hạ tầng khóa với content package. Studio verify bằng public key đóng gói sẵn.
- Snapshot có `valid_until` = min(`issued_at` + grace, `plan_expires_at`), grace mặc định 72 giờ. Hết hạn thì Studio dùng `fallback_capabilities` (Free) đã ký trong snapshot. Snapshot không đáng tin thì Studio dùng Free đóng gói sẵn.
- Capability của một phiên được chốt lúc start và giữ tới khi kết thúc.
- Ma trận Free/Pro nằm ở server (`App\Entitlements\CapabilityMatrix`), contract cố định tên capability. Grant lẻ theo `game_pack`, `theme`, `voice`, có thể có hạn.
- Game pack có `access_tier` (free/premium) nằm trong manifest đã ký. Cloud tự kiểm quyền khi phục vụ package premium.
- Nguồn plan đi qua adapter `BillingProvider`. Hiện có `ManualBillingProvider`: admin đặt plan, audit đầy đủ. Billing thật (Stripe, App Store…) là một implementation khác, không đổi contract.
- Mọi thay đổi plan/grant được ghi cùng transaction với audit; lỗi audit rollback cả thay đổi quyền. Khóa dòng tài khoản trước khi ghi để tuần tự hóa thay đổi đồng thời, kể cả khi chưa có subscription/grant.

## Alternatives

- **Kiểm entitlement online mỗi lần start:** đơn giản nhưng vi phạm local-first; mất cloud là không live được.
- **Token JWT có claim:** tương đương về bảo mật, nhưng thêm định dạng và thư viện thứ hai. Dùng lại Ed25519 + JCS giữ một cơ chế ký duy nhất đã có scenario đa ngôn ngữ.
- **Grace dài (30 ngày):** thuận tiện hơn nhưng thu hồi/hạ plan chậm tới 30 ngày. 72 giờ đủ cho sự cố mạng thường gặp.

## Consequences

- Thu hồi quyền hoặc hạ plan có hiệu lực ngay trên Cloud (download), trên Studio chậm nhất `valid_until` (≤ grace).
- Studio cần đồng hồ hợp lý: snapshot có `issued_at` sau đồng hồ máy hơn 5 phút bị từ chối, nên lùi giờ không kéo dài được grace. Tiến giờ chỉ làm hết hạn sớm.
- Đổi ma trận Free/Pro chỉ cần đổi server. Thêm capability mới là thay đổi contract (schema v2 hoặc field optional).
- Khóa ký dùng chung với content package. Tách khóa theo mục đích là việc của 16.03 (secret manager) nếu cần.

## Status

Accepted (2026-11-15, work package 12.06).

## Tài liệu liên quan

- [ADR index](./README.md)
- [Entitlements plan](../../services/core-api/plans/06-entitlements.md)
- [Contracts: Entitlement v1](../../contracts/README.md#entitlement-v1)
- [Functional flows](../architecture/FUNCTIONAL_FLOWS.md)
