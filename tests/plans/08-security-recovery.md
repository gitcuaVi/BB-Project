# 15.04 — Kiểm tra an toàn đầu vào và khôi phục

- Overlay kiểm tên người chơi và comment chứa HTML bằng các bài [chat và bảng xếp hạng](../../apps/overlay/tests/chatLeaderboard.test.tsx) và [render câu hỏi](../../apps/overlay/tests/components.test.tsx). Các giá trị hiện dưới dạng văn bản trong DOM.
- Local API kiểm Origin/Host qua [bootstrap](../../crates/local-api/tests/bootstrap.rs), token và schema command qua [commands](../../crates/local-api/tests/commands.rs), role và schema `hello` qua [state sync](../../crates/local-api/tests/state_sync.rs).
- SQLite dùng subprocess dừng trước commit trong [repository](../../crates/persistence-sqlite/src/tests/repository.rs) và [round durability](../../crates/persistence-sqlite/src/tests/rounds/durability.rs). Sau reopen, các test kiểm kết quả, điểm, voice job và audit ở cùng trạng thái, rồi thử lại để xác nhận không cộng điểm trùng. [Voice cancel recovery](../../crates/local-api/tests/voice_cancel_recovery.rs) kiểm receipt hủy sau khi Local API khởi động lại.
- Gitleaks quét lịch sử Git với output redact trong [CI 16.01a](../../infrastructure/plans/01-ci-security.md). [Local auth](../../crates/local-api/src/auth.rs) kiểm `Debug` che token control và overlay. [Engine ingestion](../../crates/game-engine/tests/ingestion.rs) kiểm `Debug` che raw chat, token và định danh từ event.

```powershell
cargo test --workspace --locked
Set-Location apps/overlay
npm run test -- --run tests/chatLeaderboard.test.tsx tests/components.test.tsx
```

Đã chạy lại Rust workspace và 33 test Overlay trên Windows ngày 2026-11-26. Các bài trên đều đạt.

## Tài liệu liên quan

- [Kiểm thử hệ thống](../PLAN.md)
- [Overlay chat và leaderboard](../../apps/overlay/plans/04-chat-leaderboard.md)
- [Engine recovery](../../crates/game-engine/plans/05-recovery.md)
- [CI và phát hành](../../infrastructure/PLAN.md)
