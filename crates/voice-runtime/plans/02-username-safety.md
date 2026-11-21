# 10.02 — Username safety

- [x] Loại control character, URL và markup.
- [x] Giới hạn grapheme/độ dài đọc.
- [x] Danh sách từ không được đọc.
- [x] Mapping `_`, số và emoji.
- [x] Fallback “người chơi mã XXXX”.
- [x] Tests chống prompt injection và nội dung quảng cáo.

## Nghiệm thu

- Username không thể thay đổi phần còn lại của announcement.
- Input độc hại không được đọc nguyên văn.

## Kết quả (2026-11-21)

`username::spoken_name(&Participant) -> SpokenName`.

### Chuẩn hóa và allowlist

- Chuẩn hóa NFC, sau đó chỉ giữ chữ cái, chữ số và khoảng trắng.
- `_ - .` thành khoảng trắng. Emoji, dấu câu, control, zero-width và bidi override bị bỏ.
- Vì tên chỉ còn chữ/số/khoảng trắng, nó không thể thêm câu, dấu `:` hay markup vào announcement.

### Bỏ hẳn tên, dùng fallback

Các trường hợp sau dùng fallback thay vì đọc một phần tên:

- Có dấu hiệu URL/handle/markup trên text gốc: `http`, `www`, `://`, các đuôi tên miền, `@`, `< >`, `{ } [ ]`.
- Dãy số dài hơn 4 chữ số (số điện thoại, mã quảng cáo).
- Không còn chữ cái nào sau khi lọc.
- Chứa từ cấm:
  - Quảng cáo, prompt injection và từ thô tục tiếng Anh: so khớp theo nguyên từ hoặc cụm từ sau khi bỏ dấu.
  - Từ thô tục tiếng Việt: so khớp khi còn dấu, để không nhầm từ thường (ví dụ "lớn").

### Giới hạn và fallback

- Tối đa 5 từ và 24 grapheme (crate `unicode-segmentation`), cắt ở ranh giới từ.
- Fallback "người chơi mã XXXX": 4 chữ số ổn định từ FNV-1a của (platform, platform_user_id). Không đọc ID gốc.

Validation: 4 test. Gồm tên tiếng Việt, NFD → NFC, emoji và ký tự ẩn; giới hạn từ/grapheme; 16 input độc hại (URL, markup, quảng cáo, số điện thoại, prompt injection tiếng Anh/Việt, thô tục, rỗng); từ thường không bị nhầm; fallback ổn định theo danh tính.

## Tài liệu liên quan

- [Voice Runtime plan](../PLAN.md)
- [Announcement template](./01-announcement-template.md)
- [Security rules](../../../docs/standards/CODING_STANDARDS.md)
