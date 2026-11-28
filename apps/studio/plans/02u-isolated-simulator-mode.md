# 08.02u — Runtime Simulator tách khỏi phiên live

- [x] Cho phép mở Studio với `--simulator`, dùng thư mục dữ liệu và discovery dành riêng cho lượt thử.
- [x] Bật ingress opt-in chỉ cho event có nguồn `simulator` và tính nguồn thử trong preflight của chế độ này.
- [x] Kiểm quyền của ingress, phân biệt nguồn và cách ly SQLite khi mở lại.

Work package này cung cấp runtime và host cho chế độ thử. Điều khiển kịch bản từ cửa sổ Studio thuộc phần tiếp theo. Kết nối YouTube live cần connector theo kế hoạch 09.

Thoát Studio trước rồi mở lại với `live-quiz-studio.exe --simulator`. Tiêu đề cửa sổ hiện **Simulator**, preflight hiện **Nguồn thử Simulator**. Gói và lựa chọn trong chế độ này nằm trong thư mục `simulator` của dữ liệu ứng dụng. Chọn một gói trong hồ sơ thử để thỏa điều kiện preflight.

Bài kiểm loopback chạy runtime live và Simulator song song với cùng thư mục gốc. Test kiểm hai discovery file, kiểm quyền control/overlay, gửi event Simulator và đọc lại SQLite sau khi tắt runtime để đối chiếu phiên thử.

## Tài liệu liên quan

- [08.02 — Onboarding và preflight](./02-onboarding.md)
- [Event Simulator](../../../tools/event-simulator/PLAN.md)
- [ADR 0025 — Simulator event ingress](../../../docs/decisions/0025-simulator-event-ingress.md)
- [ADR 0048 — Hồ sơ dữ liệu riêng cho Simulator](../../../docs/decisions/0048-studio-simulator-profile.md)
