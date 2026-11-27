# 08.02h — Đọc trang catalog Cloud

- [x] Gọi change feed với `Studio-Version`, device token và cursor opaque.
- [x] Kiểm schema và chuyển trang thành thay đổi publish/deprecate/revoke có kiểu.
- [x] Phân biệt cursor hết hạn và kiểm đọc lại cùng trang qua HTTP fixture.

Client chỉ đọc và xác thực trang. Runtime điều phối sau sẽ cập nhật trạng thái cache và chỉ lưu cursor khi commit xong trang.

Giới hạn body là 2 MiB và tối đa 200 thay đổi. Client dùng cùng HTTPS transport của 08.02g. Metadata manifest chỉ được nhận ở change `package_published`, cùng kiểu `PublishedPackage` mà downloader dùng. Cursor hết hạn được nhận diện từ HTTP 410 và mã `sync_cursor_expired`.

Đã kiểm toàn bộ 11 fixture hợp đồng, HTTP loopback đọc lại cùng cursor chứa ký tự cần URL encode, thứ tự publish/deprecate/revoke và phản hồi cursor hết hạn. Studio runtime có 36 test đạt và Clippy sạch trên Windows GNU.

## Tài liệu liên quan

- [08.02 — Onboarding và preflight](./02-onboarding.md)
- [08.02g — Tải tài nguyên đã ký](./02g-resumable-package-download.md)
- [Cloud Sync v1](../../../contracts/plans/04-cloud-sync.md)
