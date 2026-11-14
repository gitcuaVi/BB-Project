# 01.05 — Domain tests

## Công việc

- [x] Table tests cho normalization.
- [x] Boundary tests cho timer.
- [x] Property tests cho Unicode input.
- [x] Property tests cho idempotency.
- [x] Golden tests cho RoundResult và leaderboard.

## Nghiệm thu

- Có coverage cho mọi reason code.
- Fuzz/property test không panic.

## Kết quả

Tổng: 116 test (68 unit + 48 integration). Property test dùng bộ sinh có seed trong `tests/support` (in seed khi lỗi).

| Loại | File | Nội dung |
|---|---|---|
| Table | `tests/normalization_table.rs` | Đủ bảng `LIGHTER` (kế hoạch tổng mục 8.1), tiếng Việt NFC/NFD, image word, multiple choice, exact number theo 3 locale |
| Boundary timer | `src/scoring/window.rs`, `rules.rs`, `tests/round_scoring.rs` | `from - 1`, `from`, `until`, `until + 1`; bonus đủ tại `from`, bằng 0 tại `until`; làm tròn xuống |
| Property Unicode | `tests/normalization_properties.rs`, `tests/scoring_properties.rs` | 5.000 case/property cho normalizer; 1.000 phiên × 3 loại câu hỏi cho `score_round`: không panic |
| Property idempotency | `tests/scoring_properties.rs`, `tests/round_scoring.rs`, `tests/leaderboard.rs` | Nhân đôi mọi event không đổi kết quả; đảo/xáo input; replay và replay lặp; restore giữa phiên |
| Golden | `tests/golden.rs` + `tests/golden/three-round-session.json` | Assessment, `RoundResult` và top leaderboard của 3 vòng; đã kiểm tay từng con số. Cập nhật: `UPDATE_GOLDEN=1` |
| Reason code | `tests/reason_codes.rs` | Một vòng thật sinh ra mọi reason code chạm tới được; code duy nhất, snake_case |
| Ranh giới module | `tests/module_boundaries.rs` | `[dependencies]` chỉ có `serde`, `unicode-normalization`; `src/` không chứa API đồng hồ/I/O (`SystemTime`, `Instant::now`, `std::fs`, `std::net`, `tokio`...) |

Ghi chú: `input_too_long` không chạm tới được qua `AnswerEvent`, vì `AnswerText` ≤ 500 code point ≤ 2.000 byte, đúng bằng giới hạn normalizer. Code này được test trực tiếp ở normalizer: unit test và test biên byte.

## Tài liệu liên quan

- [Domain plan](../PLAN.md)
- [Testing standards](../../../docs/standards/TESTING.md)
- [System testing plan](../../../tests/PLAN.md)
