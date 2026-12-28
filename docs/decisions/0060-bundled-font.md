# 0060 — Overlay và Studio mang theo font Baloo 2

## Bối cảnh

Trước đây hai giao diện dùng font hệ thống, bắt đầu từ Segoe UI. Chữ và chiều cao dòng vì thế khác nhau giữa các máy và khác với máy đã đo bố cục. Overlay cần chữ đậm, đọc được khi video bị nén, có đủ dấu tiếng Việt và chữ số cùng bề rộng để đồng hồ không rung.

## Quyết định

1. **Dùng Baloo 2** (SIL Open Font License 1.1), bản variable 400–800, chỉ hai phần Latin và tiếng Việt, tổng 42 KB.
2. **Tệp font nằm trong repository**, ở `apps/overlay/public/fonts` và `apps/studio/shell/fonts`. Studio không có bước build và không đọc tệp của Overlay, nên mỗi bên giữ một bản. Test của Studio so hai bản với nhau.
3. **`OFL.txt` đi kèm font** ở cả hai nơi. Bản cài đặt có tệp này trong thư mục `overlay/fonts`.
4. **CSP của Studio thêm `font-src 'self'`.** CSP của Overlay đã cho phép sẵn qua `default-src 'self'`.
5. **Font hệ thống vẫn đứng sau Baloo 2**, vì tên người xem có thể dùng chữ khác.

## Phương án đã cân nhắc

- **Nạp từ Google Fonts:** cần mạng khi live, để lộ địa chỉ IP cho bên thứ ba và phải nới CSP.
- **Cài qua npm:** thêm một dependency chỉ để lấy hai tệp tĩnh, trong khi Studio không có bước build để dùng nó.
- **Giữ font hệ thống:** không thêm tệp, nhưng bố cục đã đo chỉ đúng trên máy có cùng font.

## Hệ quả

- Đổi hoặc nâng font thì phải thay cả hai nơi và đo lại bề rộng chữ trong `apps/overlay/src/layout/textMetrics.ts`.
- Chữ ngoài Latin và tiếng Việt vẫn hiện bằng font của máy.

## Trạng thái

Chấp nhận (2026-12-24). Từ 2026-12-28, phần nói về Studio được thay bằng [ADR 0061](./0061-studio-flat-look.md); quyết định này chỉ còn áp dụng cho Overlay.

## Tài liệu liên quan

- [07.06 — Giao diện Overlay](../../apps/overlay/plans/06-visual-design.md)
- [08.07 — Phòng điều khiển](../../apps/studio/plans/06-control-room.md)
- [Module dependencies](../architecture/MODULE_DEPENDENCIES.md)
