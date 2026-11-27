# 0035 — Cache nguyên tử cho content package

## Bối cảnh

Studio cần chuyển byte đã xác minh thành bản nội dung offline mà Engine có thể pin. Câu hỏi tham chiếu tài nguyên trong phiên bản đã ký và cả hai cần tồn tại khi gói được công bố sẵn sàng.

## Quyết định

Runtime Studio xác minh các buffer bất biến rồi giao dữ liệu cho SQLite. Transaction IMMEDIATE ghi manifest gốc, metadata, câu hỏi theo thứ tự và byte tài nguyên. Migration 7 lưu tài nguyên theo `(package_id, asset_id)` và xóa theo quan hệ với gói. Retry cùng manifest là no-op khi cache đủ, xung đột identity hoặc gói revoked bị từ chối.

## Phương án đã cân nhắc

Lưu file riêng và ghi metadata sau rename cần quy trình phục hồi giữa hệ thống file và SQLite. Bảng tài nguyên cho phép rollback toàn bộ gói với một transaction. Chi phí là dung lượng SQLite và WAL tăng theo byte tài nguyên.

## Hệ quả

Engine dùng repository pin đã có. Public contract và migration cũ giữ nguyên. Downgrade migration 7 bỏ tài nguyên và tắt readiness của các gói bị ảnh hưởng. Sau nâng cấp lại, cùng manifest đã xác minh có thể bổ sung tài nguyên trước khi gói trở lại trạng thái ready. Đồng bộ Cloud và phục vụ tài nguyên tới Overlay thuộc các phần tiếp theo.

## Trạng thái

Chấp nhận cho 08.02f.

## Tài liệu liên quan

- [08.02f — Cache gói đã xác minh](../../apps/studio/plans/02f-verified-package-cache.md)
- [ADR 0034 — Xác minh content package](./0034-studio-package-verification.md)
