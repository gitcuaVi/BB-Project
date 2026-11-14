# 01.02 — Chuẩn hóa đáp án

## Quy tắc exact-word

- Trim khoảng trắng đầu/cuối.
- Case normalization Unicode.
- Không sửa chính tả.
- Không xóa khoảng trắng giữa.
- Không xóa từ thừa.
- Không dùng AI.

## Công việc

- [ ] Viết normalizer trait.
- [ ] Viết ExactWordNormalizer.
- [ ] Viết MultipleChoiceNormalizer.
- [ ] Viết ExactNumberNormalizer theo locale cấu hình.
- [ ] Đặt giới hạn input trước normalize.

## Nghiệm thu

- ` lighter ` khớp `LIGHTER`.
- `a lighter`, `lightr`, `light er` không khớp.
- Test Unicode và chuỗi chứa emoji không panic.

## Tài liệu liên quan

- [Domain plan](../PLAN.md)
- [Scoring plan](./03-scoring.md)
- [Testing standards](../../../docs/standards/TESTING.md)
