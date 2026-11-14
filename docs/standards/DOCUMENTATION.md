# Quy tắc tài liệu

## Cấu trúc

- `README.md`: điểm vào và định hướng đọc.
- `PLAN.md`: phạm vi, work packages, dependency và nghiệm thu module.
- `plans/*.md`: một chức năng đủ nhỏ để code/verify độc lập.
- `docs/architecture`: quan hệ ổn định của hệ thống.
- `docs/operations`: đọc code, vận hành và xử lý sự cố.
- `docs/decisions`: quyết định kiến trúc có hậu quả dài hạn.

## Quy tắc nội dung

- Tài liệu mô tả behavior và ownership, không sao chép toàn bộ code.
- Dùng đúng từ vựng domain.
- Mỗi command/event/table quan trọng có owner.
- Mọi tài liệu kết thúc bằng `## Tài liệu liên quan`.
- Link dùng đường dẫn tương đối để repository có thể di chuyển.
- Khi code và tài liệu khác nhau, phải sửa cùng commit.

## Khi nào tạo ADR

- Thêm hoặc đổi công nghệ chính.
- Đổi dependency direction.
- Đổi persistence/transport.
- Đổi rule công bằng/scoring.
- Chấp nhận một trade-off bảo mật hoặc vận hành đáng kể.

## Tài liệu liên quan

- [Chỉ mục tài liệu](../README.md)
- [ADR index](../decisions/README.md)
- [Chỉ mục triển khai](../../IMPLEMENTATION_INDEX.md)
- [Hướng dẫn đọc code](../operations/READING_GUIDE.md)

