# 08.04b — Public settings

- [x] Schema settings công khai có giá trị mặc định, dùng lại bảng `app_settings` đã có.
- [x] Chỉ lưu các trường có kiểu; không có khóa tự do nên không có chỗ cho secret.
- [x] Đọc/ghi qua IPC có kiểm định; không cần migration mới.

Settings công khai là ba trường của `app_settings`: `audio_volume_percent` (0–100, mặc định 100), `raw_comment_retention_hours` (0–8760, mặc định 0) và `completed_session_retention_hours` (0–87600, mặc định 720). `locale` giữ nguyên `vi-VN` và chưa cho sửa. `PublicSettings` ở persistence kiểm phạm vi khi tạo và khi giải mã (`deny_unknown_fields`), nên một trường lạ như `openai_api_key` bị từ chối thay vì bị lưu. Bản ghi thay thế bằng một câu lệnh `UPDATE`, nên lưu lặp lại cùng giá trị vô hại và lưu lỗi không để trạng thái nửa vời. Không có migration mới vì các cột đã có từ 0001 và 0003.

Studio đọc và ghi qua `public_settings` và `save_public_settings`. Lệnh lưu nhận ba số và trả `settings_invalid` nếu ngoài phạm vi; panel chặn click lặp khi đang lưu và chỉ hiển thị giá trị Engine trả về. Mở DB riêng cho mỗi thao tác như bộ chọn gói, vì Engine giữ kết nối của nó.

Lưu ý phạm vi: `audio_volume_percent` mới được lưu, chưa có consumer áp dụng vào Voice Runtime hoặc Overlay. Giữ bình luận thô khác 0 cũng chưa bật việc ghi bình luận thô (02.04); trường này chỉ là cửa sổ giữ cho khi một writer được thêm.

Bài kiểm persistence xác nhận mặc định, lưu lặp, đọc lại sau mở lại, phạm vi, trường lạ và lỗi khi thiếu singleton. Bài kiểm lifecycle xác nhận giá trị còn sau khi khởi động lại runtime với Engine đang chạy. Bài kiểm shell xác nhận một lệnh cho mỗi lần lưu, chặn số không nguyên và không hiển thị view sai kiểu.

## Tài liệu liên quan

- [08.04 — Settings và secrets](./04-settings-secrets.md)
- [08.04a — Kho secret](./04a-secret-vault.md)
- [02.04 — Privacy và retention](../../../crates/persistence-sqlite/PLAN.md)
