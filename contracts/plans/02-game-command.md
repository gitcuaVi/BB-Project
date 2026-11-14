# 00.02 — Game Command

## Phạm vi

Command từ Studio tới Game Engine: tạo phiên, chuẩn bị câu, bắt đầu, đóng, bỏ qua, phát lại voice và kết thúc.

## Công việc

- [ ] Định nghĩa `command_id`, `session_id`, `expected_state` và payload.
- [ ] Định nghĩa command result: accepted, rejected, duplicate.
- [ ] Chuẩn hóa error code, không dùng error text để điều khiển logic.
- [ ] Tạo fixture cho transition hợp lệ và không hợp lệ.

## Nghiệm thu

- Gửi lại cùng `command_id` không chạy hai lần.
- Command sai state bị từ chối với error code xác định.

## Tài liệu liên quan

- [Contracts plan](../PLAN.md)
- [Contract rules](../../docs/architecture/CONTRACT_RULES.md)
- [Game Engine plan](../../crates/game-engine/PLAN.md)
