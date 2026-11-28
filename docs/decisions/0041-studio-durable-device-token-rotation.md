# 0041 — Studio lưu dấu xoay vòng token trong Credential Manager

## Bối cảnh

Token Cloud chỉ dùng được một lần trong request refresh. Windows Credential Manager cần nhiều mục lưu để chứa hai token có thể dài tới 4 KiB mỗi token.

## Quyết định

Host Studio xử lý lần lượt các thao tác với credential thiết bị. Khi lệnh đồng bộ catalog nhận `token_expired` theo hợp đồng, host ghi marker đang xoay vòng vào Credential Manager trước khi gửi refresh. Marker này chặn đọc token qua cả restart. Sau khi nhận cặp token mới, host ghi đủ các phần và công bố marker hoạt động, rồi thử lại lệnh đồng bộ một lần. Marker hoạt động giữ định dạng của bản đã phát hành. Phản hồi giới hạn tần suất cho phép khôi phục marker trước đó với số phần chưa bị thay đổi.

## Hệ quả

Một refresh bị gián đoạn hoặc thiết bị bị thu hồi dẫn tới yêu cầu kích hoạt lại. Khi Studio mở lại, form nhận mã kích hoạt mới có thể thay thế bản ghi đang chờ. Chỉ cửa sổ chính được yêu cầu đồng bộ một trang catalog qua IPC. Kết quả IPC giới hạn ở tiến độ và mã lỗi.

## Tài liệu liên quan

- [08.02m — Xoay vòng token trong host Windows](../../apps/studio/plans/02m-desktop-device-token-rotation.md)
- [ADR 0033 — Credential thiết bị do Studio native sở hữu](./0033-studio-device-credential-vault.md)
- [ADR 0040 — Studio xử lý refresh token như thao tác dùng một lần](./0040-studio-device-token-refresh.md)
