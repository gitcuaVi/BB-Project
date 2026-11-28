# 0040 — Studio xử lý refresh token như thao tác dùng một lần

## Bối cảnh

Cloud xoay vòng refresh token khi cấp cặp token mới. Gửi lại token đã bị xoay có thể thu hồi cả chuỗi xác thực, kể cả khi lần gửi trước mất phản hồi.

## Quyết định

Native client gửi `POST /v1/auth/token/refresh` tới đúng Cloud origin qua cấu hình HTTP của luồng kích hoạt. Request chứa device ID và refresh token. Client xác minh response thuộc đúng thiết bị và cả hai token đã thay đổi. Phản hồi bị gián đoạn, sai cấu trúc hoặc không phù hợp phân loại hợp đồng được trả về dưới dạng kết quả chưa xác định. Tự động gửi lại và redirect đều tắt.

## Hệ quả

Host cần điều phối một lượt refresh cho mỗi thiết bị, lưu cặp token mới trước khi dùng và giữ dấu trạng thái nếu quá trình bị gián đoạn. Với kết quả chưa xác định, host phải ngăn tái sử dụng token đã gửi. Phản hồi giới hạn tần suất theo hợp đồng cho phép host chờ trước lượt thử khác.

## Tài liệu liên quan

- [08.02l — Client xoay vòng token thiết bị](../../apps/studio/plans/02l-device-token-refresh.md)
- [Cloud Core OpenAPI v1](../../contracts/openapi/cloud-core.v1.openapi.json)
