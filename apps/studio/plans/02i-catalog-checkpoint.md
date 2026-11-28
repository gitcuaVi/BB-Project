# 08.02i — Áp dụng trang catalog và lưu cursor

- [x] Lưu trạng thái catalog và cursor của thiết bị trong cùng transaction SQLite.
- [x] Giữ trạng thái thu hồi qua retry, replay từ đầu và lần tải file hoàn tất muộn.
- [x] Kiểm gián đoạn trước commit, reopen và cursor hết hạn bằng fixture.

Cache nội dung hiện dùng ID gói chung trong một thư mục dữ liệu. Gắn catalog của thư mục với Cloud origin đầu tiên và lưu cursor riêng theo thiết bị. Khi cursor hết hạn, thử lại từ đầu mà giữ catalog cũ cho đến lúc commit trang thay thế. Catalog giữ metadata publish để bước tải và chọn gói tiếp theo truy vấn.

Ba test mới dùng HTTP loopback và SQLite thật. Test xác nhận lỗi khi ghi cursor rollback cả trang, mở lại database và tải đúng trang bị ngắt, đọc lại từ đầu khi HTTP 410 giữ dấu thu hồi, và gói đã thu hồi bị chặn dù đã có trong cache hay vừa tải xong. Test cũng kiểm cursor cũ bị từ chối và reset local xóa catalog.

## Tài liệu liên quan

- [08.02 — Onboarding và preflight](./02-onboarding.md)
- [08.02h — Đọc trang catalog Cloud](./02h-cloud-catalog-page.md)
- [Cloud Sync v1](../../../contracts/plans/04-cloud-sync.md)
- [ADR 0037 — Cursor và trạng thái catalog commit cùng nhau](../../../docs/decisions/0037-durable-catalog-checkpoint.md)
