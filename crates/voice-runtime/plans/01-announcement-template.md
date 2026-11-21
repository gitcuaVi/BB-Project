# 10.01 — Announcement template

- [x] Template answer/winner/correct count/no-winner.
- [x] Format số giây và số người theo tiếng Việt.
- [x] Giới hạn tổng độ dài câu đọc.
- [x] Template version lưu cùng voice job.
- [x] Unit tests bằng golden strings.

## Nghiệm thu

- Cùng RoundResult và template version tạo cùng text.
- Không cần LLM để soạn nội dung công bố.

## Kết quả (2026-11-21)

`template::announce(&RoundResult) -> Announcement`, version `vi-1`. Mọi nội dung lấy từ `RoundResult` do Domain chấm:

| Trường hợp | Câu đọc |
|---|---|
| Có người thắng | "Đáp án đúng là {answer}. Người trả lời đúng nhanh nhất là {tên}, sau {s} giây. Có {n} người trả lời đúng." |
| Chỉ một người đúng | Câu cuối là "Chỉ có một người trả lời đúng." |
| Không ai đúng | "Đáp án đúng là {answer}. Chưa có ai trả lời đúng câu này." |

- **Số:** giây làm tròn 0,1 với dấu phẩy thập phân (2400 ms → "2,4", 3000 → "3"); số người phân tách hàng nghìn bằng dấu chấm ("1.234").
- **Độ dài:** tổng tối đa 240 ký tự; vượt thì bỏ câu đếm người trước. Đáp án (trusted content) vẫn được bỏ control/xuống dòng và giới hạn 120 ký tự.
- **Lưu cùng voice job:** `Announcement` mang `template_version` và `name_redacted`. Voice job (10.04) lưu các field này khi được tạo.

Tên người thắng đi qua [10.02](./02-username-safety.md). 10.02 được làm cùng commit vì template phụ thuộc tên đã làm sạch.

Validation: 3 test golden string, injection và định dạng số/độ dài. Tên độc hại không thêm được câu: luôn đúng 3 câu, giữ nguyên prefix/suffix.

## Tài liệu liên quan

- [Voice Runtime plan](../PLAN.md)
- [Username safety](./02-username-safety.md)
- [Functional flows](../../../docs/architecture/FUNCTIONAL_FLOWS.md)
