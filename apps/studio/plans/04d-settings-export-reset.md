# 08.04d — Export và reset settings

- [x] Xuất public settings ra tệp, không kèm secret hoặc token thiết bị.
- [x] Reset public settings về mặc định; xóa secret là thao tác riêng có xác nhận.
- [x] Kiểm: tệp xuất chỉ chứa header định dạng và ba trường công khai.

Tệp xuất là JSON `{"format":"live-quiz-studio.public-settings","version":1,"settings":{…}}`. Tài liệu được dựng chỉ từ `PublicSettings`, nên khóa API, token thiết bị và URL Browser Source không thể lọt vào, kể cả khi sau này thêm trường mới vào nơi khác. `PublicSettings` giờ serialize phẳng đúng như dạng nó đọc vào, nên phần `settings` của tệp đọc lại được bằng cùng kiểu; chưa có lệnh nhập vì chưa có nhu cầu.

Studio mở hộp thoại lưu của Windows rồi mới giữ khóa runtime để ghi, nên điều khiển vòng không bị chặn trong lúc người dùng chọn chỗ lưu. Tệp được ghi vào tệp tạm `.partial` cạnh đích rồi đổi tên; ghi lỗi không để lại tệp dở và không làm hỏng tệp cũ. Đóng hộp thoại trả `false` và panel không báo gì.

Reset ghi giá trị mặc định của schema (âm lượng 100, bình luận thô 0 giờ, phiên đã kết thúc 720 giờ) bằng cùng câu lệnh lưu. Reset hỏi xác nhận và không động đến khóa API, kích hoạt thiết bị hay bộ câu hỏi đã chọn; thu hồi khóa vẫn là nút riêng ở 08.04a. Hằng số mặc định nằm ở persistence và có test so với một cơ sở dữ liệu mới tạo, để lệch với migration bị phát hiện.

Bài kiểm persistence xác nhận serialize phẳng đọc lại được và reset giữ nguyên lựa chọn gói. Bài kiểm runtime xác nhận nội dung chính xác của tệp xuất và việc ghi lỗi không để lại tệp; bài kiểm lifecycle xuất, đọc lại và reset trên runtime thật. Bài kiểm shell xác nhận hủy hộp thoại không báo thành công, các nút bị khóa khi đang xuất và reset cần xác nhận.

## Tài liệu liên quan

- [08.04 — Settings và secrets](./04-settings-secrets.md)
- [08.04b — Public settings](./04b-public-settings.md)
- [08.04a — Kho secret](./04a-secret-vault.md)
