# 08.04a — Kho secret và quản lý khóa

- [x] Runtime định nghĩa loại secret, kiểm định giá trị và dịch vụ lưu/thu hồi qua trait kho.
- [x] Host Windows lưu secret trong Credential Manager theo profile live hoặc simulator.
- [x] IPC `secret_status`, `save_secret`, `revoke_secret`; không có lệnh đọc giá trị.
- [x] Panel nhập khóa OpenAI, xóa ô nhập sau khi gửi và hiển thị trạng thái đã cấu hình.
- [x] Kiểm: giá trị sai định dạng bị từ chối, Debug không lộ giá trị, cập nhật ghi đè, thu hồi xóa, hồ sơ simulator tách biệt, UI không giữ giá trị.

Loại đầu tiên là `openai_api_key`: bắt đầu bằng `sk-`, 20–256 ký tự ASCII in được, không có khoảng trắng bên trong; khoảng trắng hai đầu được cắt. Định dạng chỉ lọc lỗi nhập; Studio chưa gọi OpenAI nên chưa biết khóa có hiệu lực. Việc xác thực với nhà cung cấp thuộc 10.03.

Ô nhập được xóa ngay khi gửi và panel chỉ nhận danh sách trạng thái `is_configured`. Thu hồi hỏi xác nhận vì Studio không thể khôi phục khóa. Bản ghi nằm ở Credential Manager với phạm vi máy cục bộ, tách riêng theo profile live và simulator nên phiên thử không đọc hoặc xóa khóa thật. Lỗi kho trả mã cố định `secret_unavailable`.

Bài kiểm runtime xác nhận định dạng, ghi đè, thu hồi lặp và việc đầu vào sai hoặc kho lỗi không đổi secret đang có. Bài kiểm host dùng Credential Manager thật với tên mục riêng cho test, đọc lại sau khi mở lại kho và xác nhận profile simulator không thấy khóa live. Bài kiểm shell xác nhận một lệnh duy nhất cho mỗi lần gửi, ô nhập được xóa, thông báo lỗi không lặp lại giá trị và thu hồi cần xác nhận.

## Tài liệu liên quan

- [08.04 — Settings và secrets](./04-settings-secrets.md)
- [ADR 0053 — Kho secret một chiều](../../../docs/decisions/0053-studio-write-only-secrets.md)
