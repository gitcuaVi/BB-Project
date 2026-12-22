# 12.07 — Nhập câu hỏi từ CSV

Cloud chỉ có API, chưa có trang web soạn câu hỏi. Lệnh này để người vận hành soạn bộ câu hỏi trong Excel rồi đưa vào Cloud của mình.

- [x] Lệnh `core:import-questions` đọc CSV, cập nhật bản nháp và publish.
- [x] File mẫu `resources/question-import-template.csv` và script cho Cloud local.

## Quyết định

- **File là nội dung đầy đủ của bộ**, thứ tự câu theo thứ tự dòng. Bộ được tìm theo tên trong các bộ chưa lưu trữ; hai bộ trùng tên thì từ chối.
- **Giữ `question_id`**: câu cũ được nhận ra theo nội dung câu hỏi (NFC, gộp khoảng trắng, không phân biệt hoa thường). Sửa đáp án hay đổi thứ tự vẫn là câu cũ; sửa chính câu hỏi là xóa câu cũ và thêm câu mới. Vì vậy một file không được có hai câu hỏi trùng nhau.
- **Không xóa ngầm**: câu có trong bộ mà không có trong file làm lệnh dừng và liệt kê; chỉ xóa khi có `--delete-missing`.
- **Một transaction**: sửa bản nháp, audit và publish cùng thành công hoặc cùng không. Chạy lại cùng file không tạo version mới.
- **Báo mọi lỗi một lần** kèm số dòng như Excel hiển thị. Contract `catalog-question-write-request` vẫn là lần kiểm cuối.
- **Không nhập câu hỏi ảnh**; bộ đang có câu kèm ảnh thì bị từ chối để không mất ảnh.
- Audit `catalog_questions_imported` chỉ ghi số câu thêm/sửa/xóa, không ghi nội dung.

## Nghiệm thu

- 41 test trong `ImportQuestionsCommandTest`, chạy trên SQLite và PostgreSQL 17.
- Chạy trong Docker local: file mẫu, tên bộ có dấu nháy, tên file tiếng Việt, file sai bảng mã, xóa câu, bộ 500 câu (khoảng 8 giây). Client Cloud của Studio tải và xác minh được bộ đã nhập.

## Tài liệu liên quan

- [Cloud Core API plan](../PLAN.md)
- [Catalog và authoring](./02-catalog-authoring.md)
- [Chạy Cloud ở local](../../../docs/operations/LOCAL_CLOUD.md)
