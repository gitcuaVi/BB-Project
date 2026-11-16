# 03.03 — Event ingestion

## Công việc

- [x] Validate PlatformEvent.
- [x] Route comment/gift/status theo handler.
- [x] Bounded queue và backpressure.
- [x] Ghi local receive time trước xử lý.
- [x] Metrics accepted/rejected/dropped.

## Nghiệm thu

- Burst không làm runtime hết bộ nhớ.
- Event lỗi bị quarantine và không crash session.

## Phạm vi và API

`EventIngestion::new(binding, capacity, quarantine_capacity)` tạo FIFO single-owner gắn session/platform/room/clock epoch. `enqueue_json(&engine, bytes, stamp)` nhận JSON contract chung, không raw payload nền tảng. Worker capture `IngressStamp` trước decode/queue, gồm monotonic clock/epoch và UTC audit; wire local timestamp bị thay bằng stamp này. Validation dùng PlatformEvent của Connector Core, không tạo rule/schema riêng.

Mỗi event tối đa 16 KiB trước parse; queue 1–4096 event, quarantine 1–128 mã lỗi. Queue đầy drop newest và trả Backpressure; caller giảm intake/drain rồi retry stamp gốc trước receipt mới hơn. Không có retry buffer vô hạn. Reject malformed/oversized/wrong source/session/epoch/clock regression; quarantine chỉ giữ enum reason và evict oldest khi đầy. Extensions bị bỏ; Debug không chứa raw chat, token hoặc identity.

Worker gọi `drain_and_poll(&mut engine, current_clock, nonzero_budget)`: mở countdown theo stamp của đầu FIFO khi tới hạn, dispatch tối đa budget event, chỉ poll close/score/voice khi hết backlog. `has_pending` báo cần drain tiếp. Store failure propagate; event chưa dispatch giữ trong queue khi opening commit lỗi. Answer đã dispatch còn buffer nếu scoring commit lỗi. `process_next` là primitive cho owner tự điều phối; không được poll đóng vòng trước khi drain xong. Một owner điều phối ingress/commands/poll; scheduler và multi-source fan-in chưa nằm trong 03.03.

| Event | Handler / tác động |
|---|---|
| comment | Capture round ID lúc enqueue; kiểm lại session/round/epoch/state/window, chuyển Domain AnswerEvent với original local receipt time |
| gift | Đăng ký participant, trả count informational; không award, không tạo voice/effect |
| like_batch / follow / share / join / subscription | Đăng ký participant idempotent, trả event type informational |
| connector_status | Trả connector health kể cả paused; không chuyển state phiên/vòng |

User events yêu cầu active và không recovery-required. Comment retry cùng ID/payload/stamp trong vòng trả DuplicateAnswer; payload conflict bị quarantine. Durable dedup toàn session/platform/restart và expiration thuộc 03.04; full ingress recovery thuộc 03.05. RoutedEvent là telemetry/kết quả dispatch, không phải durable notification hoặc reward command. Không thêm migration, raw storage, network connector, Local API hay UI behavior trong work package này.

## Metrics và nghiệm thu

Counters saturating: queued_total, accepted_total (dispatch thành công), rejected_total (boundary + dispatch), dropped_total (overflow), duplicate_total và quarantine_evicted_total; high_watermark là độ dài queue lớn nhất. Không có label user ID/raw payload. Queue depth đọc qua queued_len; quarantine lấy qua take_quarantined.

15 integration tests kiểm cả valid/invalid PlatformEvent fixture corpus, đủ 8 event types; burst 10000 lượt giữ queue đúng capacity, overflow/retry, quarantine eviction/Debug redaction, receipt timestamp chống giả platform/wire time, inclusive boundary và late processing, stale round/session/epoch/clock, paused status và recovery block. Worker test xác nhận còn backlog không đóng vòng, delayed countdown không kéo dài window, store failure giữ event và retry được.

40 test Engine và 287 test toàn Rust workspace đạt; fmt/Clippy all-targets/all-features `-D warnings` sạch. Không đổi public contract/schema/generated types. Dependency vào Connector Core dùng common validator; serde_json từ dev chuyển runtime, không thêm external crate/version. Quyết định: [ADR 0015](../../../docs/decisions/0015-bounded-event-ingestion.md). Tiếp theo: [03.04](./04-command-idempotency.md).

## Tài liệu liên quan

- [Game Engine plan](../PLAN.md)
- [Platform Event contract](../../../contracts/plans/01-platform-event.md)
- [Connector Core plan](../../connector-core/PLAN.md)
