# 07.02 — Overlay state sync

- [x] WebSocket handshake bằng overlay token.
- [x] Apply snapshot atomically.
- [x] Apply delta theo sequence.
- [x] Phát hiện gap và yêu cầu resync.
- [x] Reconnect exponential backoff.

## Nghiệm thu

- Refresh Browser Source hiển thị đúng state trong thời gian mục tiêu.
- Delta trùng không tạo effect hai lần.

## Kết quả

- **Validate message:** mọi message từ mạng đi qua validator sinh từ `contracts/json-schema` bằng Ajv standalone (`scripts/generate-validators.mjs` → `src/contract/validators.generated.js`).
    - Bundle không có `eval`/`new Function`, nên CSP trong `index.html` giữ `script-src 'self'`.
    - `npm run check:generated` fail nếu file sinh ra lệch với schema.
    - Kiểu trong `src/contract/types.ts` viết tay tạm cho tới 13.01 contracts-ts, và chỉ dùng sau khi đã validate.
- **Reducer `applyStreamMessage`** (pure):
    - Snapshot thay toàn bộ view. Delta thay nguyên khối entity theo `delta_type`.
    - Comment dedup theo `comment_id`. Effect dedup theo `effect_id`: nhớ 200 ID gần nhất, kể cả khi server replay delta với sequence mới.
    - Message không qua validator → `resync_request` với lý do `apply_failed`, không đoán state.
- **Quy tắc sync** (`syncRules.ts`): chạy đúng 4 scenario `contracts/fixtures/scenarios/state-sync/` (cùng fixture với reference implementation).
- **`OverlayConnection`:**
    - URL `ws(s)://<host>/ws/overlay?token=<token>`, token lấy từ URL Browser Source. Thiếu token thì hiện hướng dẫn, không kết nối.
    - Mỗi lần (re)connect gửi `hello` kèm cursor để server replay delta. Mất kết nối vẫn giữ state cuối, kèm banner.
    - Backoff 0,5 → 10 giây, ×2, jitter ≤ 20%. `stop()` đóng socket, huỷ timer, không reconnect.
- **Nghiệm thu:**
    - "Delta trùng không tạo effect hai lần": có test.
    - "Refresh hiển thị đúng state": ở phía overlay, state dựng đủ từ snapshot đầu tiên (render được mọi fixture snapshot). Thời gian mục tiêu sẽ đo end-to-end khi có Local API (05.04).

## Tài liệu liên quan

- [Overlay plan](../PLAN.md)
- [Game State contract](../../../contracts/plans/03-game-state.md)
- [Local API plan](../../../crates/local-api/PLAN.md)
