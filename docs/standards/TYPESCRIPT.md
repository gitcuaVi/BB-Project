# Quy tắc TypeScript và React

## TypeScript

- Bật strict mode; không dùng `any` nếu không có comment/issue giải thích.
- Dữ liệu ngoài process phải qua runtime validator, không chỉ type assertion.
- Types sinh từ contract không sửa tay.
- Discriminated union cho event/state.
- Không swallow rejected promise.

## React

- Component render state; business rule nằm ngoài component.
- Overlay không tính điểm, không tự quyết định deadline.
- State server authoritative; local state chỉ dành cho presentation.
- Effect phải cleanup WebSocket, timer, audio và listener.
- Không đưa raw HTML từ user vào DOM.

## Realtime UI

- Snapshot được apply atomically.
- Delta chỉ apply khi sequence kế tiếp hợp lệ.
- Mất sequence phải resync, không đoán.
- Animation/effect có ID để chống phát lặp.
- Timer hiển thị dựa trên deadline, không giảm biến mỗi giây.

## Performance

- Chat list và effects có giới hạn.
- Không rerender toàn overlay cho mỗi timer tick nếu có thể cô lập.
- Image/avatar có fallback, timeout và size policy.
- Theo dõi long task và FPS trong OBS.

## Tooling bắt buộc

- Lint, format, type-check.
- Unit/component tests.
- Build production cho Studio và Overlay riêng.

## Tài liệu liên quan

- [Quy tắc code chung](./CODING_STANDARDS.md)
- [Testing standards](./TESTING.md)
- [Overlay plan](../../apps/overlay/PLAN.md)
- [Studio plan](../../apps/studio/PLAN.md)

