# 08.02j — Chọn bộ câu hỏi đã tải trong Studio

- [x] Liệt kê theo trang các version cục bộ có thể dùng và hiển thị trạng thái ngừng đề xuất.
- [x] Lưu đúng package đã chọn và dùng lựa chọn đó cho mục bộ câu hỏi trong preflight.
- [x] Chặn gói đã thu hồi và kiểm trạng thái sau khi mở lại Studio.

Cửa sổ Studio chỉ nhận metadata hiển thị của những package đã cài. Lựa chọn được xác minh ở SQLite trong transaction và giữ qua restart. Catalog thu hồi gói thì SQLite xóa lựa chọn đó cùng lúc. Engine vẫn kiểm package trong transaction bắt đầu phiên. Việc khởi tạo lượt tải từ catalog Cloud thuộc phần tiếp theo.

Hai test tích hợp kiểm phân trang 25 mục, bỏ qua gói thiếu câu hỏi bật, giữ nguyên lựa chọn khi chọn lại, đọc lại sau restart, ngừng đề xuất và thu hồi. Đã chạy Studio Windows GNU với profile thử nghiệm riêng. WebView2 hiển thị trạng thái danh sách rỗng, hiển thị title dạng text, lưu gói qua IPC và từ chối gói sau khi bị thu hồi.

## Tài liệu liên quan

- [08.02 — Onboarding và preflight](./02-onboarding.md)
- [08.02i — Catalog và cursor](./02i-catalog-checkpoint.md)
- [ADR 0038 — Studio lưu lựa chọn theo package ID](../../../docs/decisions/0038-studio-local-pack-selection.md)
