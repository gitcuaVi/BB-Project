# 0042 — Cửa sổ Studio đọc catalog Cloud từ cache SQLite

## Bối cảnh

Cloud gửi một nguồn thay đổi có cursor. Studio cần duyệt các phiên bản đã đồng bộ kể cả lúc kết nối bị gián đoạn, giữ đúng trạng thái thu hồi và tương thích.

## Quyết định

Host đọc danh sách theo trang tối đa 25 gói từ SQLite của Cloud origin đang cấu hình. Con trỏ duyệt là package ID cuối trang. Native runtime so sánh phiên bản Studio với mức tối thiểu đã lưu. IPC đưa sang cửa sổ metadata hiển thị và trạng thái. WebView gửi tối đa 10 yêu cầu trang Cloud liên tiếp mỗi lần bấm đồng bộ, sau đó đọc lại các trang đã commit trong SQLite.

## Hệ quả

Catalog vẫn hiển thị dữ liệu đã đồng bộ khi Cloud gián đoạn. Gói thu hồi và mục chưa có metadata để tải bị loại khỏi danh sách. Sau thay đổi đã commit, Studio yêu cầu bộ chọn gói cục bộ đọc lại trạng thái.

## Tài liệu liên quan

- [08.02n — Duyệt catalog Cloud trong Studio](../../apps/studio/plans/02n-cloud-catalog-browser.md)
- [ADR 0037 — Cursor và trạng thái catalog commit cùng nhau](./0037-durable-catalog-checkpoint.md)
- [ADR 0041 — Dấu xoay vòng token trong Credential Manager](./0041-studio-durable-device-token-rotation.md)
