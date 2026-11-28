# 0037 — Cursor và trạng thái catalog commit cùng nhau

## Bối cảnh

Mất kết nối, lỗi ghi SQLite hoặc nhiều lượt sync có thể khiến một trang chưa được áp dụng. Catalog cũng có thể nhận thu hồi trước khi byte của gói tải xong.

## Quyết định

Migration 8 gắn thư mục dữ liệu với một Cloud origin và lưu cursor theo thiết bị. Cache hiện có dùng ID gói chung cho thư mục đó. Studio đọc trang qua HTTP rồi chuyển các change cho SQLite. Transaction IMMEDIATE so sánh cursor đã đọc, áp dụng trang theo thứ tự và ghi cursor cuối cùng. Cursor hết hạn dẫn đến một lần thử lại từ đầu. Cursor cũ vẫn còn nếu lần thử lại thất bại.

Trạng thái catalog chỉ tiến từ phát hành sang ngừng đề xuất rồi thu hồi. Metadata phát hành đã có giữ nguyên. Thu hồi chặn cả việc chọn gói trong cache cho phiên mới và thao tác cài đặt đến muộn. Cache của phiên đã pin vẫn giữ byte để dùng tiếp. Trạng thái ngừng đề xuất được lưu riêng trong catalog để gói đã cache vẫn sử dụng được khi chọn rõ version.

## Hệ quả

Reset dữ liệu local dọn catalog và cursor cùng cache. Đổi Cloud origin cần thư mục dữ liệu khác hoặc reset theo quy trình hiện có. Trang được commit bao gồm metadata catalog, còn byte gói được tải theo nhu cầu. Kho thông tin xác thực Windows tiếp tục giữ cặp token.

## Tài liệu liên quan

- [08.02i — Áp dụng trang catalog](../../apps/studio/plans/02i-catalog-checkpoint.md)
- [ADR 0035 — Cache nguyên tử](./0035-verified-package-cache.md)
- [Cloud Sync v1](../../contracts/plans/04-cloud-sync.md)
