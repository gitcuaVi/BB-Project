# 05.02 — Ephemeral local session token và role control/overlay

## Phạm vi

Gói này gồm:

- Xác thực cục bộ cho các route của Local API.
- Implement port `voice::OverlayAuthenticator` của [05.01c](./01c-voice-artifact-serving.md).

Gói này không gồm:

- Command API (05.03).
- WebSocket handshake (05.04).
- Studio UI cấp URL/token (08).
- OBS tạo Browser Source (11).

## Công việc

- [x] `LocalAuth::generate()`: sinh token control duy nhất cho mỗi lần chạy, 32 byte từ OS CSPRNG (`getrandom`), mã hóa unpadded base64url 43 ký tự.
- [x] `issue_overlay(client_id)`: cấp token cho từng Browser Source.
  - Cấp lại cho cùng client sẽ rotate: token cũ hết hiệu lực.
  - Tối đa 8 client.
  - Có `revoke_overlay` để thu hồi.
- [x] Role `Control`/`Overlay` và `LocalPrincipal`. `require(bearer, role)` trả 401 khi token sai, hết hiệu lực hoặc bị thu hồi, và 403 khi sai role.
- [x] `LocalAuth` implement `OverlayAuthenticator`: overlay token → `OverlayClientId`, control token → 403 trên voice routes.
- [x] Một hàm parse `Authorization: Bearer` dùng chung. HTTP routes không nhận token từ query.
- [x] CORS deny-by-default và reject Origin không hợp lệ: đã có từ 05.01a/b, giữ nguyên.

## Hành vi

### Lưu trữ token

- Server chỉ giữ SHA-256 của token, không giữ token gốc. Lookup theo digest nên thời gian lookup không phụ thuộc nội dung token.
- Token sai độ dài bị reject trước khi hash.
- Không có token nào nằm trong discovery file, log hoặc `Debug`. `LocalSessionToken` in ra `<redacted>`; muốn lấy giá trị phải gọi `expose()` một cách tường minh.

### Thời hạn token

Token chỉ sống trong memory nên hết hạn khi process dừng. Trong lúc chạy, token overlay hết hiệu lực khi bị rotate hoặc revoke. Token control không rotate trong lần chạy.

### Đồng bộ và lỗi

- `RwLock` đồng bộ, không giữ qua `.await`. Nếu lock bị poison thì tiếp tục với dữ liệu hiện có, vì registry không có invariant nằm giữa hai bước ghi.
- OS CSPRNG lỗi thì `generate`/`issue_overlay` trả `LocalAuthError::Entropy`, không fallback sang nguồn yếu hơn.

### Cấp phát token

CLI bootstrap vẫn không tạo token (`voice: None`). Embedding app (Studio) giữ `LocalAuth` và token control, cấp token overlay cho URL Browser Source.

WebSocket của Overlay (07.02) gửi token qua `?token=` vì browser không đặt được header cho WebSocket. 05.04 sẽ dùng `LocalAuth::require` với giá trị đó, chỉ cho route `/ws/overlay`. Media và ACK vẫn chỉ nhận header.

## Validation

5 test mới:

- 4 unit test:
  - Token đúng độ dài và alphabet, khác nhau giữa các lần sinh, `Debug` không lộ token.
  - Tách role control/overlay; reject token lạ, rỗng, ngắn hoặc 4 KiB.
  - Rotate, revoke và giới hạn số client.
  - Parse bearer: chỉ chấp nhận một giá trị `Bearer <token>`.
- 1 HTTP test với `LocalAuth` thật:
  - Overlay token được 200, control token bị 403.
  - Token đặt trong query bị 401.
  - Token cũ sau rotate bị 401, token mới được 200; sau revoke bị 401.

Kết quả: Local API 37 test, Rust workspace 352 test đạt; fmt/Clippy `-D warnings` sạch.

Dependency `getrandom` 0.3 (feature `std`) đã có trong lock qua dependency khác. Xem [ADR 0022](../../../docs/decisions/0022-local-session-auth.md).

## Tài liệu liên quan

- [Local API plan](../PLAN.md)
- [Voice artifact serving 05.01c](./01c-voice-artifact-serving.md)
- [Overlay state sync 07.02](../../../apps/overlay/plans/02-state-sync.md)
- [Kế hoạch kiến trúc tổng](../../../LIVE_QUIZ_STUDIO_IMPLEMENTATION_PLAN.md)
