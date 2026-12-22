# 08.06 — Gói hỗ trợ

- [x] Xuất một tệp JSON gồm phiên bản Studio và Windows, tình trạng kết nối, trạng thái OBS, chuyển trạng thái phiên và vòng, mã lỗi và phần cuối nhật ký.
- [x] Không có secret, bình luận, tên hay ID người xem, câu hỏi, tên bộ câu hỏi và tên nguồn nhạc OBS.
- [x] Chỉ lưu vào nơi người dùng chọn; Studio không tải gói lên đâu.

## Quyết định

- **JSON, không phải ZIP.** Người dùng mở được bằng Notepad để xem trước khi gửi, và không cần thêm thư viện nén. Header `{"format":"live-quiz-studio.support-bundle","version":1}` cho phép đổi định dạng về sau.
- **Danh sách cho phép.** Mỗi trường chép từ một kiểu trạng thái có sẵn. Audit trong SQLite có cả câu hỏi và đáp án, nên truy vấn chỉ nêu đúng cột cần: ID phiên và vòng (ngẫu nhiên), revision, loại sự kiện, giờ. Giới hạn 500 dòng mới nhất mỗi loại.
- **Vòng không có giờ thực.** Vòng chạy bằng đồng hồ monotonic, nên gói chỉ cho biết thứ tự. Đối chiếu giờ bằng `transitions.sessions` và nhật ký.
- **Nhật ký là phần chữ tự do duy nhất.** Lấy 256 KiB cuối, bỏ dòng bị cắt, che secret lần nữa và thay tên tài khoản Windows trong đường dẫn bằng `[user]`. Việc che dựa trên mẫu đã biết, nên giao diện vẫn nhắc người dùng đọc lại.
- **Hỏng một phần vẫn xuất được.** Phần không đọc được nằm trong `missing_sections` với mã lỗi và nguyên nhân, đồng thời ghi vào nhật ký.
- **Không chặn điều khiển vòng.** Khóa runtime chỉ giữ lúc chép trạng thái trong bộ nhớ; đọc SQLite, đọc nhật ký và ghi tệp diễn ra sau đó.
- **Dependency `windows-version`** (chỉ ở host) cho số bản Windows mà không cần `unsafe`; crate này đã có trong lockfile qua Tauri.

## Giới hạn

- Studio không khởi động được thì chưa xuất được gói. Hộp thoại lỗi chỉ ra vị trí nhật ký để gửi thay.
- Gói chưa có số đo hiệu năng (FPS, độ trễ, CPU/RAM); phần đó thuộc mục metrics của 16.04.

## Kiểm ngày 2026-12-22

- Test runtime chạy một vòng Simulator thật rồi xác nhận gói có đủ chuyển trạng thái mà không có đáp án, người xem, tên bộ câu hỏi hay tên nguồn OBS.
- Cửa sổ thật (bản debug, hồ sơ Simulator): bấm nút mở hộp thoại lưu, hủy không tạo tệp và không báo gì, lưu tạo tệp đọc được.

## Tài liệu liên quan

- [Studio plan](../PLAN.md)
- [08.04c — Che secret trong nhật ký](./04c-log-redaction.md)
- [Runbook sự cố](../../../docs/operations/RUNBOOKS.md)
- [Hạ tầng và phát hành](../../../infrastructure/PLAN.md)
