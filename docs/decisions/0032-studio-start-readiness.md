# 0032 — Readiness cho lệnh bắt đầu phiên Studio

## Bối cảnh

Studio cần tránh mở phiên khi chưa có connector, nội dung hoặc nguồn phát voice. Local API đã phục vụ `/ready` và xử lý retry qua Engine worker.

## Quyết định

Studio cập nhật `Readiness` từ checklist. Khi Studio cấu hình cờ cho `CommandApi`, Local API dùng chính cờ đó cho `/ready` và kiểm trước khi đưa `start_session` mới vào Engine. Worker tra cứu cache và durable receipt trước, vì thay đổi tình trạng kết nối có thể xảy ra giữa commit và retry. Preflight chưa đạt trả HTTP 503 và giữ ID cho lần gửi lại. Engine tiếp tục kiểm phiên bản pack và pin nội dung trong transaction.

## Phương án đã cân nhắc

Chặn tại giao diện bỏ sót caller gửi lệnh trực tiếp. Middleware HTTP có thể chặn trước khi worker nhận ra receipt cũ. Kiểm trên worker giữ bảo đảm idempotency hiện có và chỉ tác động lên nơi bật chính sách.

## Hệ quả

Studio khởi động với các blocker chưa được xác minh. Simulator và các consumer `CommandApi::new` giữ hành vi hiện tại. Các command điều khiển phiên đang mở và recovery giữ luồng hiện tại. JSON Schema của command và result vẫn dùng v1.

## Trạng thái

Chấp nhận trong 08.02b.

## Tài liệu liên quan

- [08.02b — Kiểm tra preflight khi bắt đầu phiên](../../apps/studio/plans/02b-start-session-preflight.md)
- [ADR 0018 — Loopback bootstrap](./0018-loopback-bootstrap.md)
- [ADR 0023 — Command API qua một Engine worker thread](./0023-command-api-worker.md)
