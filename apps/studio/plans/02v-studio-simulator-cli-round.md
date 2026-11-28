# 08.02v — Kiểm một vòng Studio qua Event Simulator CLI

- [x] Chạy CLI Simulator với fixture JSONL vào runtime Studio chế độ thử.
- [x] Kiểm Engine nhận đáp án trong cửa sổ, dedup event và ghi điểm đúng.
- [x] Đọc lại điểm và phiên thử sau khi tắt runtime.

Integration test dùng native bearer của runtime trong biến môi trường process con. Các nút điều khiển kịch bản thuộc phần giao diện tiếp theo.

CLI gửi ba event trong một vòng thử. Studio nhận hai event đáp án và nhận diện một event trùng. Sau khi Engine ghi kết quả vòng, test tắt runtime và đọc lại SQLite để xác nhận chỉ người trả lời đúng có điểm với đúng một đáp án. Bản ghi nằm trong hồ sơ Simulator.

```powershell
cargo test -p live-quiz-event-simulator --test end_to_end --locked simulator_cli_scores_an_isolated_studio_round_once
```

## Tài liệu liên quan

- [08.02 — Onboarding và preflight](./02-onboarding.md)
- [08.02u — Hồ sơ Simulator](./02u-isolated-simulator-mode.md)
- [Event Simulator](../../../tools/event-simulator/PLAN.md)
