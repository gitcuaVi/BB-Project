# 0039 — Studio dùng đĩa làm bộ đệm tải gói Cloud

## Bối cảnh

Một package có thể chứa tới 1 GiB. Studio cần giữ được phần đã tải khi HTTP gián đoạn và chỉ công bố package sau khi dữ liệu được ghi đầy đủ.

## Quyết định

Native installer chọn đúng package ID của Cloud origin đã đồng bộ. Sau khi kiểm chữ ký manifest, installer dùng digest manifest để đặt thư mục và digest cùng kích thước từng file để đặt tên bản tải tạm. Tệp khóa hệ điều hành cho phép một lượt cài trong thư mục dữ liệu tại mỗi thời điểm. Tải HTTP diễn ra trước khi mở transaction SQLite. Installer đọc lại nội dung câu hỏi và xác minh từng tài nguyên khi ghi cache, giữ mức cấp phát theo từng file. Cùng transaction kiểm lại catalog để chặn package vừa bị thu hồi.

## Hệ quả

Sau gián đoạn, lượt cài lại có thể dùng số byte đã lưu. Sau commit, installer dọn các file của package và báo riêng lỗi dọn dẹp nếu có. Khi caller hủy, native task giữ khóa tới khi lượt ghi file đang thực hiện kết thúc. Transaction đã bắt đầu vẫn hoàn tất. Các phiên mới thấy gói trong danh sách cục bộ sau commit.

## Tài liệu liên quan

- [08.02k — Cài gói Cloud qua bộ đệm tải trên đĩa](../../apps/studio/plans/02k-staged-package-install.md)
- [ADR 0036 — Tải tài nguyên theo manifest đã ký](./0036-resumable-package-download.md)
- [ADR 0037 — Catalog và cursor](./0037-durable-catalog-checkpoint.md)
