# 05.01d — Ảnh câu hỏi

## Phạm vi

Phục vụ `GET /assets/{asset_id}` cho Overlay (07.03). Trước đó Studio đã lưu ảnh của gói vào SQLite nhưng không có route nào đọc ra, nên câu có ảnh hiện ô ảnh trống. Gói này không đổi contract game-state, schema SQLite hay định dạng gói.

## Công việc

- [x] `LocalDatabase::open_session_image` đọc ảnh PNG/JPEG/WebP của gói mà phiên `active`/`paused` đang ghim.
- [x] Port `QuestionImageSource` và route trong Local API. Không cấu hình port thì route trả 503.
- [x] Studio nối port với `local.sqlite` của hồ sơ đang chạy.
- [x] Test ở cả ba lớp: SQLite, HTTP và Studio runtime.

## Hành vi

| Status | Trường hợp |
|---|---|
| 200 | Ảnh thuộc gói của phiên đang mở |
| 400 | ID không phải UTF-8 hoặc dài quá 256 ký tự |
| 403 | Host/Origin/Sec-Fetch-Site không hợp lệ (guard chung) |
| 404 | Không có phiên đang mở, ID lạ, ảnh của gói khác hoặc asset không phải ảnh |
| 500 | Lỗi đọc SQLite; body rỗng để không lộ đường dẫn local |
| 503 | Chưa cấu hình nguồn ảnh |

- **Không cần bearer.** Thẻ `<img>` không gửi được header `Authorization`, và đưa token vào URL sẽ làm lộ token. Route dùng cùng guard với `/avatar`: chỉ loopback, đúng Host/Origin, và trình duyệt không được gọi từ trang khác.
- **Giới hạn đã biết:** chương trình chạy trên cùng máy và biết asset ID thì xem được ảnh của câu chưa hỏi trong phiên đang mở. ID là chuỗi ngẫu nhiên và Overlay chỉ nhận ID khi vòng đã bắt đầu.
- Ảnh không được decode lại như avatar: byte đã được đối chiếu checksum trong manifest có chữ ký trước khi lưu. Response vẫn có `nosniff` và CSP.
- Đọc SQLite chạy trên blocking thread, mỗi ảnh mở một connection riêng nên không chờ Engine.

## Tài liệu liên quan

- [Local API plan](../PLAN.md)
- [Avatar proxy 05.01b](./01b-avatar-proxy.md)
- [Question và timer 07.03](../../../apps/overlay/plans/03-question-timer.md)
- [SQLite plan](../../persistence-sqlite/PLAN.md)
