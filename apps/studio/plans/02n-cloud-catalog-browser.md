# 08.02n — Duyệt catalog Cloud trong Studio

- [x] Liệt kê các phiên bản từ SQLite theo trang với dữ liệu của Cloud origin hiện tại.
- [x] Đồng bộ từng nhóm trang qua IPC, giữ danh sách đã có khi Cloud gián đoạn.
- [x] Hiển thị trạng thái đã tải, bản cũ và yêu cầu cập nhật Studio. Ẩn phiên bản thu hồi.
- [x] Kiểm phân trang và các trạng thái quan trọng trên giao diện.

Catalog v1 cung cấp game pack ID và phiên bản. Studio hiển thị hai trường này cho các gói Cloud. Gói đã tải vẫn có tiêu đề trong bộ chọn cục bộ. Thao tác tải gói từ danh sách thuộc phần tiếp theo.

Test runtime kiểm cache qua reopen, phân trang, gói thu hồi, gói chỉ có dấu ngừng đề xuất, trạng thái đã cài và phiên bản Studio tối thiểu. Test giao diện bằng `node --test apps/studio/tests/cloud-catalog.test.mjs` kiểm dữ liệu hiển thị dưới dạng text, phân trang, giới hạn đồng bộ, giữ catalog nếu gián đoạn và yêu cầu tải lại trạng thái kích hoạt.

## Tài liệu liên quan

- [08.02 — Onboarding và preflight](./02-onboarding.md)
- [08.02i — Ghi catalog và cursor](./02i-catalog-checkpoint.md)
- [08.02m — Xoay vòng token trong host Windows](./02m-desktop-device-token-rotation.md)
- [ADR 0042 — Đọc catalog Cloud từ cache SQLite](../../../docs/decisions/0042-studio-cached-cloud-catalog.md)
