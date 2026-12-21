# 03.08 — Ingress nhiều nguồn cho một phiên

## Trạng thái

Chưa bắt đầu. Chờ chủ sản phẩm xác nhận [ADR 0055](../../../docs/decisions/0055-multi-platform-sessions.md).

## Mục tiêu

Một session nhận event từ nhiều `(platform, room)` cùng lúc (YouTube, Facebook, TikTok) mà vẫn có một vòng, một người thắng và thứ tự theo `local_received_at`.

## Hiện trạng

`Worker::ingest` ở [ingress.rs](../../local-api/src/commands/ingress.rs) giữ một `ActiveIngress` mỗi session và trả `source_conflict` cho nguồn khác. `EventIngestion` gắn với một `IngressBinding` (session, platform, room, epoch).

## Phạm vi

- [ ] Đăng ký tập nguồn của session (tối đa 4), mỗi nguồn có `EventIngestion` riêng. Nguồn chưa đăng ký bị từ chối `source_not_registered`.
- [ ] Drain nhiều queue theo thứ tự `local_received_at`; hòa thì theo thứ tự đăng ký nguồn để kết quả tất định.
- [ ] Backpressure và quarantine tính riêng mỗi nguồn; một nguồn burst không làm mất event của nguồn khác.
- [ ] Health và metrics theo nguồn qua state stream.
- [ ] Recovery và replay: snapshot ghi tập nguồn; replay cho cùng kết quả khi có hai nguồn.

## Test bắt buộc

- Hai nguồn gửi cùng câu trả lời đúng; người nhận trước theo monotonic clock thắng, bất kể timestamp nền tảng.
- Cùng `user_id` ở hai nền tảng là hai người chơi.
- Một nguồn burst 10.000 event, nguồn kia vẫn được xử lý.
- Một nguồn mất kết nối, vòng vẫn tiếp tục.
- Replay và restart cho cùng snapshot.
- Regression: phiên một nguồn (Simulator) không đổi hành vi.

## Không làm trong 03.08

- Không thêm giá trị `facebook` vào contract (thuộc 17.02).
- Không đổi luật chấm hoặc cách chọn người thắng của Domain.

## Tài liệu liên quan

- [ADR 0055](../../../docs/decisions/0055-multi-platform-sessions.md)
- [ADR 0015](../../../docs/decisions/0015-bounded-event-ingestion.md)
- [Game Engine plan](../PLAN.md)
