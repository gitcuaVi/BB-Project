# Quy tắc kiểm thử

## Test pyramid theo module

- Domain: nhiều unit/property tests.
- Game Engine: state transition, replay và integration tests.
- Adapter: fixture/contract tests.
- UI: component/state tests và một số end-to-end flows.
- Cloud: unit, feature, contract và migration tests.

## Tên test

Tên phải mô tả điều kiện và kết quả, ví dụ:

```text
rejects_second_answer_when_first_answer_policy_is_enabled
restores_same_leaderboard_after_event_replay
requests_snapshot_when_overlay_sequence_has_gap
```

## Test bắt buộc khi sửa lỗi

1. Viết test tái hiện lỗi và thấy test fail.
2. Sửa code tối thiểu.
3. Test mới pass và suite cũ không regression.
4. Nếu lỗi do contract/architecture mơ hồ, cập nhật tài liệu.

## Fixtures

- Không chứa token hoặc dữ liệu người dùng thật.
- Có version và nguồn/ý nghĩa rõ.
- Event sequence cần deterministic.
- Golden file chỉ cập nhật khi review thay đổi mong muốn.

## Không được làm

- Không dùng sleep dài để chờ async; dùng fake clock/event synchronization.
- Không test private implementation thay vì behavior.
- Không bỏ qua flaky test; quarantine phải có issue và thời hạn.
- Không phụ thuộc API thật trong unit test.

## Tài liệu liên quan

- [Quy tắc code chung](./CODING_STANDARDS.md)
- [System testing plan](../../tests/PLAN.md)
- [Contract rules](../architecture/CONTRACT_RULES.md)
- [Functional flows](../architecture/FUNCTIONAL_FLOWS.md)

