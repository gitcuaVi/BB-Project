# 0016 — Durable event identity và command receipt registry

## Context

03.03 chỉ dedup comment trong answer buffer của vòng hiện tại. Reconnect gán local receipt time mới hoặc phát lại event sang vòng/phiên sau phải không tạo answer/effect lần hai. Session/round commands đã có journal receipt nguyên tử; không cần một RAM cache hoặc journal accepted result thứ ba.

## Decision

- `registered_command(command_id)` là virtual registry trên session_audit/round_audit; trả receipt accepted gốc. Retry kiểm receipt và fingerprint command trước current state/time, không rollback live state; command ID khác nội dung/namespace bị reject. Abort round stop và lifecycle dùng cùng ID có chủ đích, registry ưu tiên lifecycle receipt.
- `execute_round_checked` thêm optional expected RoundState, giữ `execute_round` với guard None. Guard được lưu trong RoundCause.Command, tham gia fingerprint và replay validation. Optional/default field bỏ khi None giữ JSON receipt cũ. Session command tiếp tục dùng expected SessionState đã có. Wire GameCommand/GameCommandResult, actor/auth và cache kết quả rejected ở transport thuộc Local API 05; internal APIs này cache transition đã commit, không cache typed validation/store errors.
- Core sở hữu `EventDedupStore` và allowlist PlatformEventClaim: session/revision/round cursor, platform/event ID/type, epoch và receive ms. Không có text, display name, extensions, token hoặc raw payload/hash trong port.
- SQLite dùng platform_events và unique index `(platform,event_id)` đã có từ migration 1. Transaction IMMEDIATE guard session active/paused và cả lifecycle/round cursor, rồi INSERT ON CONFLICT DO NOTHING. Không đổi schema nên không có migration mới. Cross-platform ID độc lập; cùng platform/event ID là first-writer-wins bất kể payload/receipt time mới.
- Ingestion claim durable trước dispatch cho mọi event hợp lệ từ đúng session/source. Duplicate trả DuplicateEvent, không thay participant/answer/status, không emit lại gift notification. Event bị reject do state/window cũng giữ identity để không được tái xử lý như answer hợp lệ về sau. Malformed/oversized/overflow chưa vào dispatch không claim.
- Store failure propagate trước pop queue; giữ event/stamp và không tăng dispatch metrics. Cùng ID mới payload bị duplicate; không lưu content hash để so raw chat. Low-level admit_answer vẫn là boundary volatile cho trusted owner, network event phải qua ingestion/dedup.
- Claim và in-memory admission không phải một transaction durable. Crash sau claim trước admission có thể mất answer chưa chấm; restart vòng dở vẫn recovery-required, không tự score/resume từ buffer rỗng. Đây là at-most-once admission; không cam kết exactly-once scoring hoặc khôi phục raw answers. Full recovery thuộc 03.05.
- Command receipts và event identities không có TTL riêng lúc active/paused. Giữ đến khi owner session terminal bị purge theo completed-session retention (mặc định 720 giờ, 0 là hết hạn ngay), hoặc manual delete/reset đã có. FK cascade xóa các receipt/identity cùng phiên, không cắt journal giữa phiên. Khi owner bị xóa, ID được phép dùng lại; client cần ID mới đủ duy nhất cho command/event mới.

## Alternatives

- Dedup theo payload/receive timestamp: reconnect có timestamp mới vẫn tạo answer thứ hai.
- RAM-only TTL/LRU: hết TTL, restart hoặc sang vòng mới sẽ mất dedup.
- Xóa identity giữa active session để giảm storage: mất invariant chống replay; retention phải xóa trọn terminal session.
- Lưu raw event/fingerprint để replay: mở rộng privacy/recovery ngoài phạm vi 03.04.

## Consequences

Không thêm dependency, migration hoặc public contract change. Adapter tiếp tục chỉ lưu metadata/core decisions; Domain không phụ thuộc SQL. Claim chặn stale writer trước cả duplicate lookup; app vẫn phải giữ một mutable Engine owner. Durable identity tăng storage theo số event trong phiên; retention giới hạn lịch sử sau terminal, không chạy purge tự động trong core.

## Status

Accepted (2026-11-16, work package 03.04).

## Tài liệu liên quan

- [03.04 Command/idempotency](../../crates/game-engine/plans/04-command-idempotency.md)
- [ADR 0015 Ingestion](./0015-bounded-event-ingestion.md)
- [ADR 0012 Retention](./0012-local-retention-privacy.md)
- [Local API plan](../../crates/local-api/PLAN.md)
