# 0022 — Ephemeral local session token theo role

## Context

Local API chỉ bind loopback và đã có Host/Origin guard ([ADR 0018](./0018-loopback-bootstrap.md)). Guard đó vẫn chưa ngăn được một process local khác, hoặc một trang web lừa trình duyệt, gọi API điều khiển.

Kế hoạch kiến trúc yêu cầu mỗi lần chạy tạo một session token ngẫu nhiên. Voice routes (05.01c) cần một `OverlayAuthenticator` thật gắn với client ID, để ACK chỉ được chấp nhận từ đúng overlay đã cấp.

## Decision

### Token và role

- Token control duy nhất cho mỗi lần chạy. Token overlay cấp riêng cho từng client ID, tối đa 8 client.
- Mỗi token gồm 32 byte từ OS CSPRNG, mã hóa base64url.
- Cấp lại cho cùng client sẽ rotate token. Có hàm revoke tường minh.

### Lưu trữ và lộ token

- Registry chỉ giữ SHA-256 digest và lookup theo digest.
- Token không bao giờ xuất hiện trong discovery file, log hoặc `Debug`. Giá trị chỉ lấy được qua `expose()`.

### Kênh truyền token

- HTTP routes chỉ đọc token từ `Authorization: Bearer`.
- Ngoại lệ duy nhất, giữ cho 05.04: WebSocket overlay nhận `?token=`, vì browser không đặt được header cho WebSocket. Overlay 07.02 đã implement theo cách này.

### Phân quyền theo role

Role control/overlay là enum đóng: sai token trả 401, sai role trả 403. `LocalAuth` implement `OverlayAuthenticator`, nên voice routes không cần biết cách lưu token.

## Alternatives

- **So sánh constant-time với danh sách token gốc**: phải giữ secret trong memory và thêm dependency `subtle`. Lookup theo digest đạt cùng mục tiêu. Không chọn.
- **Một token overlay chung**: ACK không gắn được với client cụ thể, và không thu hồi được từng Browser Source. Không chọn.
- **Token có TTL theo wall clock**: đồng hồ hệ thống có thể bị chỉnh. Token chỉ sống trong process, rotate/revoke tường minh là đủ cho local runtime. Không chọn.
- **Ghi token vào discovery file cho Studio đọc**: file đọc được bởi process khác, trái với ADR 0018. Studio nhúng server in-process và nhận token qua API. Không chọn.

## Consequences

- Voice routes đã có auth thật. Production vẫn cần producer 10.04 trước khi `VoicePlayback` được cấu hình.
- Command API (05.03) và WebSocket (05.04) dùng `LocalAuth::require` với role tương ứng.
- Mất process là mất toàn bộ token. Studio phải cấp lại URL overlay sau mỗi lần khởi động. OBS integration 11 sẽ cập nhật Browser Source tự động.
- Thêm dependency `getrandom` 0.3 (`std`) vào Local API; crate đã có trong lockfile. Không có dependency mới nào vào Domain/Engine.

## Status

Accepted (2026-11-21, work package 05.02).

## Tài liệu liên quan

- [05.02 plan](../../crates/local-api/plans/02-local-auth.md)
- [ADR 0021](./0021-voice-artifact-serving.md)
- [Overlay state sync 07.02](../../apps/overlay/plans/02-state-sync.md)
- [Module dependencies](../architecture/MODULE_DEPENDENCIES.md)
