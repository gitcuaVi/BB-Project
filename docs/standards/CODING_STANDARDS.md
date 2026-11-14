# Quy tắc code chung

## 1. Ưu tiên

Thứ tự ưu tiên khi quyết định thiết kế:

1. Đúng nghiệp vụ và công bằng.
2. An toàn dữ liệu và secrets.
3. Khả năng phục hồi/idempotency.
4. Dễ đọc, dễ kiểm thử và dễ vận hành.
5. Hiệu năng đã đo được.
6. Sự ngắn gọn của code.

## 2. Cấu trúc code

- Một module chỉ sở hữu một nhóm trách nhiệm đã ghi trong `PLAN.md`.
- Business rule nằm trong domain/application, không nằm trong controller, React component hoặc database query.
- Adapter phụ thuộc interface của core; core không phụ thuộc adapter.
- Không tạo `utils` hoặc `helpers` chung để chứa logic không rõ chủ sở hữu.
- File lớn hơn khoảng 400 dòng hoặc có nhiều hơn một lý do thay đổi phải được xem xét tách.
- Hàm có hơn 4 tham số nghiệp vụ nên dùng request/value object có tên.

## 3. Naming

- Dùng từ vựng thống nhất: Session, Round, Question, AnswerEvent, RoundResult, VoiceJob, PlatformEvent.
- Tên boolean bắt đầu bằng `is`, `has`, `can`, `should`.
- Tên command dùng động từ: `StartRound`, `CloseRound`.
- Tên event dùng quá khứ: `RoundStarted`, `RoundClosed`.
- Không viết tắt trừ ID, API, URL, HTTP, OBS, TTS đã phổ biến.

## 4. Error handling

- Error có code ổn định và context; message chỉ dành cho người đọc.
- Không dùng message text để điều khiển logic.
- Phân loại tối thiểu: validation, conflict, unauthorized, unavailable, timeout, internal.
- Không catch rồi bỏ qua.
- Retry chỉ áp dụng cho lỗi tạm thời và phải có backoff/giới hạn.
- External error phải được chuyển thành lỗi của adapter trước khi đi vào core.

## 5. Time và ordering

- Dùng monotonic time cho deadline và xếp hạng trong phiên.
- Dùng UTC cho dữ liệu lưu trữ/trao đổi.
- Không dùng thời gian client để quyết định người thắng.
- Event có sequence hoặc event ID khi ordering/idempotency quan trọng.
- Test rõ boundary đúng tại `accept_from` và `accept_until`.

## 6. Idempotency

- Command có `command_id`.
- Platform event có `(platform, event_id)` unique.
- Cloud upload có idempotency key.
- Voice job có `voice_job_id` và trạng thái bền vững.
- Consumer phải chịu được việc nhận lại cùng message.

## 7. Security và privacy

- Validate tất cả input ở boundary.
- Escape user content khi render.
- Có giới hạn kích thước, tần suất và queue.
- Secrets chỉ ở credential vault hoặc secret manager.
- Log mặc định không chứa raw chat, token, email hoặc thông tin thanh toán.
- Quyền mặc định là deny; chỉ mở đúng capability cần thiết.

## 8. Observability

- Log dạng structured với correlation/session/round ID.
- Metric phải có đơn vị rõ: milliseconds, bytes, events_total.
- Không dùng user ID có cardinality cao làm metric label.
- External call phải đo latency, success/error/timeout.
- Error log phải nói được hành động nào thất bại và có retry hay không.

## 9. Review checklist

- [ ] Code đúng module boundary.
- [ ] Không lặp business rule ở UI/adapter.
- [ ] Error, timeout và retry đã xử lý.
- [ ] Idempotency được chứng minh bằng test.
- [ ] Không lộ secret/PII.
- [ ] Test covers success, boundary và failure.
- [ ] Tài liệu/plan/ADR đã cập nhật.
- [ ] Cuối tài liệu có link liên quan.

## Tài liệu liên quan

- [Rust standards](./RUST.md)
- [TypeScript standards](./TYPESCRIPT.md)
- [PHP/Laravel standards](./PHP_LARAVEL.md)
- [Testing standards](./TESTING.md)
- [Module dependencies](../architecture/MODULE_DEPENDENCIES.md)

