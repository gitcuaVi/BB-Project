# 12.06 — Entitlements

- [x] Free/Pro capability matrix.
- [x] Pack/theme/voice entitlements.
- [x] Signed entitlement snapshot cho offline grace period.
- [x] Expiry/revocation rules.
- [x] Billing provider nằm sau adapter.

## Nghiệm thu

- Mất cloud ngắn không cắt phiên đang chạy.
- Không tin entitlement do client tự khai.

## Kết quả

Quyết định: [ADR 0009 — Entitlement snapshot đã ký và offline grace](../../../docs/decisions/0009-entitlement-snapshot.md).

- **Contract** (thêm trước khi code; [Entitlement v1](../../../contracts/README.md#entitlement-v1)):
    - `entitlement-snapshot` (Studio), `account-entitlements-response`, `subscription-write-request`, `entitlement-grant-request`.
    - `access_tier` (free/premium) trên game pack và trong manifest đã ký. Mã lỗi `user_not_found`.
    - Reference rules `entitlement-rules.ts` và 11 scenario sinh tự động: grace, hết hạn, plan hết hạn, giả plan, máy khác, khóa lạ, `issued_at` tương lai, grant hết hạn, không có snapshot, phiên đang chạy giữ capability.
- **Ma trận** (`App\Entitlements\CapabilityMatrix`):
    - Free: 1 nền tảng, 30 câu/phiên, không AI voice/theme/pack premium. Pro: 3, 500, có tất cả.
    - Test bảo đảm Free trùng `BUILT_IN_FREE` mà Studio đóng gói sẵn.
- **Grant:** `game_pack`, `theme`, `voice`, có thể có `expires_at`. Cấp lại cùng (kind, item) là gia hạn (idempotent), thu hồi lặp là no-op.
- **Snapshot** (`App\Entitlements\SnapshotIssuer`, `GET /v1/entitlements/snapshot`, scope `studio.sync.read`):
    - Ký Ed25519 trên JCS như manifest, gắn `device_id`.
    - `valid_until` = min(`issued_at` + `CORE_ENTITLEMENT_GRACE_HOURS` (72), `plan_expires_at`). Kèm `fallback_capabilities` (Free) đã ký. `Cache-Control: no-store`.
- **Hết hạn/thu hồi:**
    - Plan và grant hết hạn bị server bỏ ngay khi tính quyền.
    - Thu hồi grant hoặc hạ plan có hiệu lực ngay trên Cloud. Trên Studio chậm nhất tới `valid_until` (≤ grace).
    - Đổi `access_tier` cần publish version mới (patch). Version free cũ vẫn tải được.
- **Server tự kiểm quyền:** tải manifest/file của version premium cần `all_premium_packs` hoặc grant `game_pack` của chủ device, không thì 403 `entitlement_required`. Không có đường nào nhận plan/capability từ client.
- **Billing adapter:** `App\Entitlements\Billing\BillingProvider`. Hiện có `ManualBillingProvider` (admin đặt qua `PUT /v1/admin/users/{id}/subscription`), chọn bằng `CORE_BILLING_PROVIDER`. Billing thật là implementation mới, không đổi contract.
- **API admin** (scope `users.manage`, chỉ admin, có audit `entitlement_plan_set|granted|revoked`): xem, đặt plan, cấp và thu hồi grant. Mỗi người xem quyền của mình qua `GET /v1/me/entitlements`.
- **Ghi quyền nguyên tử** (`App\Entitlements\EntitlementAdministration`): đặt plan, cấp và thu hồi grant ghi cùng transaction với audit. Khóa dòng tài khoản để tuần tự hóa thay đổi đồng thời trên PostgreSQL. Nếu audit thất bại, cả quyền và audit đều rollback.
- **Nghiệm thu:** 116 test (16 mới). Pint và PHPStan level 8 sạch; test dùng SQLite in-memory, khóa đồng thời được kiểm riêng trên PostgreSQL (`tests/Feature/Concurrency`).
    - 3 regression test tái hiện lỗi audit khiến quyền bị lưu dở, rồi pass sau khi thêm transaction.
    - Migration được rollback/reapply qua Artisan, bảng quyền được tạo lại, pack/version cũ mặc định Free và byte manifest đã publish giữ nguyên.
    - Mọi operation OpenAPI cloud-core/cloud-admin có route tương ứng; không có route `/v1` ngoài contract. CI chạy lại khi OpenAPI thay đổi.
    - Contracts: 856 test, 305 fixture PHP qua 39 schema; SDK TypeScript: 83 test, generated types đồng bộ; gate tương thích contract đạt.
    - "Mất cloud ngắn không cắt phiên đang chạy":
        - Bản PHP của quy tắc Studio (`tests/Support/StudioEntitlementEvaluator`) khớp cả 11 scenario chung, gồm `running-session-keeps-capabilities`.
        - Snapshot Pro do Cloud phát vẫn start được phiên Pro sau 70 giờ offline, và về Free (đã ký) sau 72 giờ.
        - Plan hết hạn sớm thì giới hạn luôn grace.
    - "Không tin entitlement do client tự khai":
        - Sửa plan/capability trong snapshot thì sai chữ ký và về Free. Snapshot chép sang máy khác là `device_mismatch`.
        - Tham số/header client gửi kèm bị bỏ qua.
        - Package premium bị chặn khi không có quyền; Pro của tài khoản khác không áp dụng.

## Tài liệu liên quan

- [Cloud Core API plan](../PLAN.md)
- [Identity/devices](./01-identity-devices.md)
- [Studio onboarding](../../../apps/studio/plans/02-onboarding.md)
- [ADR 0009](../../../docs/decisions/0009-entitlement-snapshot.md)
