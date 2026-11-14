# 01.04 — Leaderboard

## Công việc

- [x] Aggregate điểm theo user.
- [x] Đếm số câu đúng và tổng thời gian đúng.
- [x] Implement tie-break ổn định.
- [x] Sinh top N và vị trí của một user.
- [x] Hỗ trợ snapshot/restore.

## Nghiệm thu

- Thứ tự không thay đổi khi replay cùng event log.
- Hai user bằng điểm được phân hạng đúng theo rule đã khóa.

## Kết quả

- Module `leaderboard` trong `live-quiz-domain`.
- `Leaderboard`:
    - `record_participation`: cấp thứ tự tham gia và cập nhật tên/avatar hiển thị mới nhất.
    - `apply_round(round_id, awards)`: atomic. Idempotent theo `round_id` (`AlreadyApplied`). Từ chối hai award cùng người trong một vòng và tổng vượt giới hạn contract.
    - `ranked`, `top(n)` (tối đa 50, kèm `ranked_participants_count`), `position_of`, `standing_of`.
- Tie-break (kế hoạch tổng mục 10): tổng điểm ↓ → số câu đúng ↓ → tổng thời gian đúng ↑ → thứ tự tham gia ↑ → `platform_user_id` ↑ → `platform`. Thứ tự toàn phần nên không có hai người cùng hạng. Mỗi bậc có test riêng.
- `previous_rank` = hạng ngay trước lần `apply_round` gần nhất; người mới vào bảng thì không có.
- `LeaderboardView` serialize đúng contract `leaderboard` (round-trip với fixture snapshot): ≤ 50 dòng, hạng tăng chặt.
- `LeaderboardSnapshot` (`snapshot_version` 1) là định dạng nội bộ cho recovery, sắp xếp ổn định nên cùng state cho cùng byte. `restore` từ chối snapshot không nhất quán: trùng người, trùng thứ tự tham gia, có điểm mà 0 câu đúng, version lạ.
- Quyết định:
    - Bậc 4 dùng thứ tự tham gia thay cho monotonic timestamp, vì monotonic instant không serialize được (chuẩn Rust) và không so sánh được qua restart.
    - Chỉ người có ≥ 1 câu đúng mới được xếp hạng.
    - Đã cập nhật [kế hoạch tổng mục 10](../../../LIVE_QUIZ_STUDIO_IMPLEMENTATION_PLAN.md).
- Test (`tests/leaderboard.rs`):
    - 15 test, gồm replay cùng log và replay lặp hai lần (500 phiên có seed).
    - Restore snapshot giữa phiên rồi replay toàn bộ log cho cùng kết quả như chạy liên tục (500 phiên).

## Tài liệu liên quan

- [Domain plan](../PLAN.md)
- [Scoring](./03-scoring.md)
- [Game Engine recovery](../../game-engine/plans/05-recovery.md)
