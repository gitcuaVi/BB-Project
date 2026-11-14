# Module plan: Event Simulator

## Mục tiêu

Phát PlatformEvent giả để phát triển và kiểm thử không phụ thuộc livestream thật.

## Work packages

### 06.01 — Fixture player

- [ ] Đọc JSONL fixtures.
- [ ] Phát theo timestamp gốc hoặc tốc độ tùy chỉnh.
- [ ] Pause/resume/seek.

### 06.02 — Scenario generator

- [ ] Sinh user/comment ngẫu nhiên có seed.
- [ ] Kịch bản answer đúng/sai/spam/trùng ID.
- [ ] Burst cuối vòng.

### 06.03 — CLI và UI tối thiểu

- [ ] Chọn scenario.
- [ ] Chọn event rate.
- [ ] Hiển thị accepted/rejected.

## Nghiệm thu

- Cùng seed tạo cùng event sequence.
- Mô phỏng được ít nhất 1.000 comment burst.

## Tài liệu liên quan

- [Platform Event contract](../../contracts/plans/01-platform-event.md)
- [Local API plan](../../crates/local-api/PLAN.md)
- [Testing standards](../../docs/standards/TESTING.md)
- [System testing plan](../../tests/PLAN.md)
