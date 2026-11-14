# 03.05 — Snapshot và recovery

## Công việc

- [ ] Snapshot định kỳ và tại transition quan trọng.
- [ ] Event replay từ snapshot gần nhất.
- [ ] Phát hiện phiên dở dang khi khởi động.
- [ ] Workflow continue hoặc safely terminate.
- [ ] Corruption detection và fallback snapshot trước.

## Nghiệm thu

- Kill process giữa vòng không làm hỏng database.
- Replay tạo cùng RoundResult và leaderboard.

## Tài liệu liên quan

- [Game Engine plan](../PLAN.md)
- [SQLite Persistence plan](../../persistence-sqlite/PLAN.md)
- [Troubleshooting map](../../../docs/operations/TROUBLESHOOTING_MAP.md)
