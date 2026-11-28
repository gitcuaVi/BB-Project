# 08.02p — Nghiệm thu gói Cloud chạy offline

- [x] Đồng bộ và cài gói đã ký qua Cloud loopback bằng các entry point của Studio runtime.
- [x] Tắt Cloud thử nghiệm, khởi động lại Studio và bắt đầu phiên qua Local API với gói đã chọn.
- [x] Khôi phục Engine và đối chiếu phiên bản đã pin.

Kiểm dùng Cloud fixture và trạng thái connector, voice do test cung cấp để tập trung vào catalog, cài đặt, SQLite và vòng đời Engine.

Test xác nhận game-pack preflight đạt từ SQLite sau khi Studio khởi động lại. Local API chấp nhận `start_session` và `prepare_round` sau khi server Cloud đã dừng. Khi phục hồi từ cùng SQLite, Engine đọc đúng package ID, phiên bản và vòng đã chuẩn bị.

## Tài liệu liên quan

- [08.02 — Onboarding và preflight](./02-onboarding.md)
- [08.02o — Tải bộ câu hỏi Cloud](./02o-cloud-pack-download.md)
- [08.02b — Preflight và bắt đầu phiên](./02b-start-session-preflight.md)
- [Chỉ mục triển khai](../../../IMPLEMENTATION_INDEX.md)
