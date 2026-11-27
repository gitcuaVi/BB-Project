# 0036 — Tải tài nguyên theo manifest đã ký

## Bối cảnh

Studio phải giữ phần file đã tải khi mất kết nối và xác minh byte đầy đủ trước khi đưa gói vào cache. Cloud có thể trả URL CDN ngắn hạn trên origin khác.

## Quyết định

Client Rust kiểm kích thước, SHA-256, chữ ký và identity manifest trước khi dùng danh sách file. Tài nguyên ghi theo luồng vào file tạm do caller sở hữu. Nếu file tạm còn thiếu byte, client gửi `Range` từ độ dài hiện tại và dùng SHA-256 đã ký làm strong ETag cho `If-Range`. Ghép phần còn thiếu cần `206` có Content-Range chính xác. `200` hợp lệ thay toàn bộ byte. File hoàn tất hoặc mở lại sau restart đều được kiểm checksum trước khi dùng.

Client theo một redirect `302` của endpoint file. Chuyển hướng giữ HTTPS và bearer chỉ được thêm khi request khớp đúng Cloud origin. Lỗi transport không giữ URL CDN hoặc response body.

## Phương án đã cân nhắc

Tải lại cả file sau mỗi lần mất kết nối tốn băng thông. Dùng redirect tự động làm quyền gửi bearer và số hop phụ thuộc cấu hình của thư viện HTTP. Streaming dùng lại Reqwest, SHA-256 và Tokio, với các feature `fs` và `io-util` trong Studio runtime.

## Hệ quả

Caller quản lý vòng đời file tạm cho đúng phiên bản gói. Chỉ khi có đủ file đã xác minh, runtime mới có thể dùng cache nguyên tử của 08.02f. Sync cursor và điều phối thư mục staging được triển khai riêng.

## Trạng thái

Chấp nhận cho 08.02g.

## Tài liệu liên quan

- [08.02g — Tải manifest và tiếp tục tải tài nguyên](../../apps/studio/plans/02g-resumable-package-download.md)
- [ADR 0034 — Xác minh content package](./0034-studio-package-verification.md)
- [ADR 0035 — Cache nguyên tử](./0035-verified-package-cache.md)
