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

- **Validate message:** mọi message từ mạng đi qua validator Ajv standalone sinh từ `contracts/json-schema` (package `@live-quiz-studio/contracts-ts`, 13.01).
    - Bundle không có `eval`/`new Function`, nên CSP trong `index.html` giữ `script-src 'self'`.
    - Drift check nằm ở CI `contracts-ts`.
    - Kiểu trong `src/contract/types.ts` là alias của type sinh từ schema (`@live-quiz-studio/contracts-ts`, 13.01). Validator cũng lấy từ package này.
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
    - "Refresh hiển thị đúng state": Chromium nhận lại người thắng và điểm qua Local API thật.
    - Khi WebSocket bị ngắt, Chromium hiện banner và giữ kết quả cuối. Sau reconnect, Overlay nhận cập nhật kết thúc phiên bị lỡ và giữ đúng điểm. [15.02c](../../../tests/plans/06-simulator-overlay.md)

## Tài liệu liên quan

- [Overlay plan](../PLAN.md)
- [Game State contract](../../../contracts/plans/03-game-state.md)
- [Local API plan](../../../crates/local-api/PLAN.md)
