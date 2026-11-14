# 01.03 — Chấm đáp án và tính điểm

## Công việc

- [x] Chấm đúng/sai theo QuestionType.
- [x] Kiểm tra cửa sổ `accept_from`/`accept_until`.
- [x] Áp dụng first-answer policy.
- [x] Tính base score và speed bonus bằng integer.
- [x] Trả reason code cho mọi đáp án bị loại.

## Nghiệm thu

- Boundary timestamp được test rõ inclusive/exclusive.
- Điểm không overflow và không âm.
- Một user không nhận điểm hai lần trong một vòng.

## Kết quả

- Module `scoring` trong `live-quiz-domain`. `score_round(context, answers) -> RoundScoring` là pure và deterministic. Kết quả gồm:
    - assessment cho mọi comment,
    - tối đa một `ScoreAward` mỗi người (input cho leaderboard 01.04),
    - `RoundResult` theo contract v1.
- `AnswerWindow` gồm cả hai đầu `accept_from <= t <= accept_until`. Test biên tại `from - 1`, `from`, `until`, `until + 1`. Cửa sổ rỗng bị từ chối.
- Điểm: `base + floor(max_bonus × remaining / duration)` bằng integer (u128 trung gian). Đúng ví dụ kế hoạch tổng mục 10 (140 điểm). Đúng tại `until` vẫn được điểm gốc. Tối đa 10.000 + 10.000, nên không thể overflow. `Score` không âm theo kiểu dữ liệu.
- Thứ tự chấm sắp theo `(local_received_at, platform, event_id)`, nên đảo hay xáo thứ tự input cho cùng kết quả (property test 2.000 case). Event trùng `(platform, event_id)` chỉ chấm một lần. Người thắng là đáp án đúng sớm nhất; cùng ms thì so theo `event_id`.
- Reason code ổn định: `wrong_answer`, `invalid_answer_format`, `empty_answer`, `input_too_long`, `already_answered`, `before_answer_window`, `after_answer_window`, `other_round`, `duplicate_event`.
- `ScoringRules` gồm `max_speed_bonus` (0–10.000, mặc định 50), `AnswerPolicy::FirstAnswerOnly` và `NumberLocale`, khóa theo phiên.
- Quyết định:
    - Comment không chuẩn hóa được thành đáp án không mất lượt; exact word thì mọi comment không rỗng là một lần trả lời. Đã cập nhật [kế hoạch tổng mục 8.3](../../../LIVE_QUIZ_STUDIO_IMPLEMENTATION_PLAN.md).
    - `accepted_comment_count` đếm comment trong cửa sổ của vòng, sau dedup. `unique_participants_count` đếm người có comment trong cửa sổ.
    - Đáp án công bố của multiple choice là choice key (ví dụ `B`).
    - Sửa contract `game-pack-content`: `explanation` tối đa 300 ký tự (trước là 500) để bằng `round_result.explanation`. Kèm fixture invalid `explanation-too-long`.
- Test: 9 unit test mới (window, rules) và 10 integration test (`tests/round_scoring.rs`).

## Tài liệu liên quan

- [Domain plan](../PLAN.md)
- [Answer normalization](./02-answer-normalization.md)
- [Leaderboard](./04-leaderboard.md)
