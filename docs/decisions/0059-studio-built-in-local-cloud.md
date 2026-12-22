# 0059 — Bản release của Studio đóng sẵn Cloud local

## Bối cảnh

Cloud được chạy trong Docker trên chính máy của người dùng. Chứng chỉ HTTPS của nó do Caddy tự cấp, nên không nằm trong bộ CA công khai mà Studio dùng. Trước đây chỉ bản debug thêm được CA này, qua biến môi trường. Bản cài từ installer mở từ Start menu, không có biến môi trường nào: nó vừa không biết địa chỉ Cloud, vừa không tin chứng chỉ.

## Quyết định

1. **Đóng sẵn lúc build.** `LIVE_QUIZ_BUILT_IN_CLOUD_ORIGIN` là địa chỉ mặc định, `LIVE_QUIZ_BUILT_IN_LOCAL_CA` là CA (base64 của DER). `build-installer.ps1 -LocalCloud` lấy cả hai cùng khóa ký gói từ `infrastructure/local`. Đây là cách đã dùng cho khóa ký gói và OAuth client YouTube.
2. **CA local chỉ được tin khi origin là loopback** (`localhost`, `127.0.0.0/8`, `::1`), áp dụng cho cả bản debug. Người giữ khóa của CA local không giả được Cloud ở nơi khác, kể cả khi bản build này được trỏ sang đó.
3. **Bản release không đọc CA từ môi trường lúc chạy.** `LIVE_QUIZ_CLOUD_DEV_CA` vẫn chỉ có trong bản debug.
4. **`LIVE_QUIZ_CLOUD_ORIGIN` lúc chạy vẫn được ưu tiên** hơn địa chỉ đóng sẵn, như trước.
5. **Build thường xóa CA local khỏi môi trường** và `release.json` ghi `is_local_cloud`, để không nhầm bản nội bộ với bản phát hành.

## Phương án đã cân nhắc

- **Đọc CA từ biến môi trường trong bản release:** phải đặt biến cho cả tài khoản Windows, và bất kỳ ai đổi được biến cũng thêm được CA.
- **Dùng kho chứng chỉ Windows:** tin mọi CA cài trên máy, kể cả của phần mềm chặn HTTPS, và phải cài CA local vào Windows.
- **Cho phép HTTP với localhost:** token thiết bị đi không mã hóa, và phải nới quy tắc "Cloud luôn là HTTPS" ở nhiều nơi.

## Hệ quả

- Đổi cổng, CA hoặc khóa ký của Cloud local thì phải build lại Studio.
- Test `local_cloud` chạy được cả ở chế độ release, với CA đóng sẵn.

## Trạng thái

Chấp nhận (2026-12-22).

## Tài liệu liên quan

- [Chạy Cloud ở local](../operations/LOCAL_CLOUD.md)
- [Windows release](../../infrastructure/plans/02-windows-release.md)
- [ADR 0043 — Cài bộ câu hỏi từ Cloud](./0043-studio-cloud-pack-install.md)
