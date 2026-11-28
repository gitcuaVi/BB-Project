# Module plan: Event Simulator

## Mục tiêu

Phát PlatformEvent giả để phát triển và kiểm thử không phụ thuộc livestream thật.

## Work packages

Điều kiện tiên quyết: Local API event ingress (`POST /control/events`, opt-in), xem [Local API plan](../../crates/local-api/PLAN.md).

### 06.01 — Fixture player

- [x] Đọc JSONL fixtures.
- [x] Phát theo timestamp gốc hoặc tốc độ tùy chỉnh.
- [x] Pause/resume/seek.

### 06.02 — Scenario generator

- [x] Sinh user/comment ngẫu nhiên có seed.
- [x] Kịch bản answer đúng/sai/spam/trùng ID.
- [x] Burst cuối vòng.

### 06.03 — CLI và UI tối thiểu

- [x] Chọn scenario.
- [x] Chọn event rate.
- [x] Hiển thị accepted/rejected.

## Kết quả (2026-11-21)

Crate `tools/event-simulator` (`live-quiz-event-simulator`), chi tiết tại [README](./README.md).

### 06.01

- `load_jsonl`: offset tương đối từ `local_received_at_monotonic_ms`, không được giảm, tối đa 16 KiB/dòng và 100.000 event, lỗi kèm số dòng.
- `Player`: clock inject, tốc độ 100–100000 phần nghìn, pause/resume/seek; seek về trước sẽ phát lại event.

### 06.02

- `generate(Scenario)`: SplitMix64 tự chứa, nên cùng seed sinh cùng sequence không phụ thuộc version crate ngoài.
- Comment đúng (có biến thể hoa/thường/khoảng trắng), sai, spam, gửi lại nguyên vẹn event cũ, và burst trong cửa sổ cuối.

### 06.03

CLI `generate` (in JSONL) và `send <url> <scenario|fixture> [speed|fast]`:

- Rate chọn qua tốc độ phát hoặc `duration_ms`/số comment của kịch bản.
- Điều khiển qua stdin `p/r/s/x/q`.
- Kết thúc in summary theo status và code.
- Token chỉ lấy từ `LQS_CONTROL_TOKEN`.

"UI tối thiểu" là CLI; UI đồ họa thuộc Studio 08.

## Nghiệm thu

- Cùng seed tạo cùng event sequence: unit test so sánh toàn bộ timeline và giá trị tham chiếu của PRNG.
- Mô phỏng được ít nhất 1.000 comment burst: test end-to-end gửi 1.200 event (burst 1.000) qua Local API vào Engine + SQLite thật. Duplicate đúng bằng số event trùng, 0 reject/backpressure, chỉ người đúng có điểm.
- [15.03b](../../tests/plans/05-simulator-load.md) đo burst 1.000 comment trong 1,47 giây với bản release trên Windows, 100 event/giây trong đủ 60 giây và 10.000 người chơi trong một phiên.
- [08.02v](../../apps/studio/plans/02v-studio-simulator-cli-round.md) chạy executable CLI với runtime Studio chế độ Simulator và xác minh kết quả vòng trong SQLite thử.
- 12 test của simulator; Rust workspace 379 test đạt; fmt/Clippy `-D warnings` sạch. CI `rust` thêm path `tools/**`.

Chưa có:

- `serve`/dev runtime tự mở SQLite và seed pack. Cần composition của Studio 08 hoặc import content (cloud sync).

Xem [ADR 0025](../../docs/decisions/0025-simulator-event-ingress.md).

## Tài liệu liên quan

- [Platform Event contract](../../contracts/plans/01-platform-event.md)
- [Local API plan](../../crates/local-api/PLAN.md)
- [Testing standards](../../docs/standards/TESTING.md)
- [System testing plan](../../tests/PLAN.md)
