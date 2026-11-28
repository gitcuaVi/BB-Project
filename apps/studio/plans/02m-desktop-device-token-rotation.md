# 08.02m — Xoay vòng token trong host Windows

- [x] Lưu dấu đang xoay vòng trước khi gọi Cloud và chỉ công bố cặp token mới sau khi ghi đủ các phần vào Credential Manager.
- [x] Nối refresh vào lệnh đồng bộ một trang catalog của host. Chỉ thử lại request đã hết hạn một lần sau khi lưu token mới.
- [x] Cho phép nhập mã kích hoạt mới nếu lượt xoay vòng không thể phục hồi.
- [x] Kiểm Credential Manager thật và các nhánh hết hạn, giới hạn tần suất, mất phản hồi, thu hồi.

Work package này cung cấp IPC đồng bộ một trang cho cửa sổ chính. Giao diện duyệt catalog và tải gói dùng IPC ở bước tiếp theo.

Test host dùng Credential Manager thật với target riêng cho mỗi fixture và đọc lại từ store mới. Test runtime dùng HTTP loopback để kiểm mã lỗi Cloud kích hoạt nhánh refresh. Kiểm luồng hiển thị form kích hoạt lại với trạng thái IPC mô phỏng.

## Tài liệu liên quan

- [08.02 — Onboarding và preflight](./02-onboarding.md)
- [08.02d — Kích hoạt thiết bị trong Studio](./02d-device-activation-desktop.md)
- [08.02l — Client xoay vòng token](./02l-device-token-refresh.md)
- [ADR 0040 — Refresh token dùng một lần](../../../docs/decisions/0040-studio-device-token-refresh.md)
- [ADR 0041 — Dấu xoay vòng token trong Credential Manager](../../../docs/decisions/0041-studio-durable-device-token-rotation.md)
