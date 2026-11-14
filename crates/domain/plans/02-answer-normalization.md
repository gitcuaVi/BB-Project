# 01.02 — Chuẩn hóa đáp án

## Quy tắc exact-word

- Trim khoảng trắng đầu/cuối.
- Case normalization Unicode.
- Không sửa chính tả.
- Không xóa khoảng trắng giữa.
- Không xóa từ thừa.
- Không dùng AI.

## Công việc

- [x] Viết normalizer trait.
- [x] Viết ExactWordNormalizer.
- [x] Viết MultipleChoiceNormalizer.
- [x] Viết ExactNumberNormalizer theo locale cấu hình.
- [x] Đặt giới hạn input trước normalize.

## Nghiệm thu

- ` lighter ` khớp `LIGHTER`.
- `a lighter`, `lightr`, `light er` không khớp.
- Test Unicode và chuỗi chứa emoji không panic.

## Kết quả

- Module `normalization` trong `live-quiz-domain`. Trait `AnswerNormalizer` là pure, deterministic và không panic. Enum `Normalizer::for_question(question_type, number_locale)` chọn normalizer. Đáp án trong game pack và comment đi qua cùng normalizer rồi so sánh bằng `==`.
- `ExactWordNormalizer` (dùng cho cả `image_word`):
    - Trim → NFC → chữ hoa Unicode không phụ thuộc locale (`ß` → `SS`) → NFC.
    - Giữ nguyên khoảng trắng giữa, dấu câu, emoji và ký tự vô hình (`lighter!`, `lighter🔥`, `ice  cream` đều sai).
- `MultipleChoiceNormalizer`: sau trim phải là đúng một chữ A–D, không phân biệt hoa/thường. `B.`, `đáp án B`, `Ｂ` đều không hợp lệ.
- `ExactNumberNormalizer`:
    - So theo giá trị: `08` = `8.0` = `8`, `-0` = `0`.
    - `NumberLocale` gồm `plain` (`1234.5`), `english` (`1,234.5`) và `vietnamese` (`1.234,5`). Phân cách hàng nghìn phải đúng nhóm 3 chữ số.
    - Đáp án trong game pack luôn dùng định dạng contract, không theo locale.
- Giới hạn input 2.000 byte (500 code point × 4) được kiểm tra trước mọi xử lý → `InputTooLong`. Lý do loại khác: `EmptyAfterTrim`, `InvalidFormat`.
- Test:
    - 21 unit test mới, gồm đủ bảng ví dụ `LIGHTER` trong kế hoạch tổng mục 8.1.
    - 6 property test, mỗi property 5.000 case có seed (`tests/normalization_properties.rs`): không panic, deterministic, idempotent, chỉ bỏ khoảng trắng hai đầu, output số luôn canonical.
- Quyết định:
    - Thêm NFC vào rule exact-word, vì chữ có dấu gõ dạng tổ hợp (NFD) và dựng sẵn trông giống hệt nhau. NFC là tương đương chuẩn của Unicode, không bỏ dấu; đã cập nhật [kế hoạch tổng mục 8.1](../../../LIVE_QUIZ_STUDIO_IMPLEMENTATION_PLAN.md) và [functional flow](../../../docs/architecture/FUNCTIONAL_FLOWS.md).
    - Dependency `unicode-normalization`: thuần tính toán, không I/O.
    - Property test dùng bộ sinh input có seed tự viết (`tests/support`) thay vì `proptest`. `proptest` kéo theo `getrandom` 0.4, mà crate này cần MinGW binutils đầy đủ trên toolchain GNU hiện tại.

## Tài liệu liên quan

- [Domain plan](../PLAN.md)
- [Scoring plan](./03-scoring.md)
- [Testing standards](../../../docs/standards/TESTING.md)
