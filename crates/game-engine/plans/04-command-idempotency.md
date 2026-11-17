# 03.04 — Command và idempotency

## Công việc

- [x] Command registry theo command_id.
- [x] Event dedup theo platform/event_id.
- [x] Reject expected_state không khớp.
- [x] Cache command result để trả lại khi retry.
- [x] Expiration policy sau khi session kết thúc.

## Nghiệm thu

- Retry command không tạo transition lần hai.
- Reconnect connector không chấm trùng comment.

## Registry và optimistic checks

`registered_command(command_id)` tra virtual registry trên durable lifecycle/round journals. Receipt accepted cùng command/fingerprint trả lại nguyên bản; retry không tạo transition/score/voice job thứ hai và không rollback live state, kể cả state đã đổi hoặc restart. ID khác nội dung hoặc dùng lại giữa namespace session/round bị reject. Abort gắn round stop vào cùng lifecycle command là ngoại lệ có chủ đích, registry trả lifecycle receipt.

Session command dùng expected SessionState hiện có. `execute_round_checked(command, expected_round_state, clock, timing)` thêm optimistic RoundState check; optional guard nằm trong receipt fingerprint và replay validation. Retry receipt đã có kiểm fingerprint trước current-state guard. `execute_round` giữ tương thích với expected None; đổi guard trên cùng accepted command ID là conflict. JSON guard None được bỏ để đọc/ghi receipt v1 cũ.

Phạm vi là cache core transition đã commit, không cache typed validation/store errors. Public GameCommand/GameCommandResult, actor/auth, mapping expected game_state và cache rejected wire result thuộc Local API 05; không thêm wire handler/schema/SDK trong 03.04.

## Event dedup và failure behavior

`EventDedupStore` nhận PlatformEventClaim allowlist chỉ ID/type/session/revision/cursor/epoch/receive ms. SQLite dùng platform_events/unique platform_events_dedup đã có; transaction IMMEDIATE kiểm owner active/paused và lifecycle/round cursor rồi INSERT ON CONFLICT DO NOTHING. Không đổi schema hoặc migration đã phát hành.

Ingestion claim trước pop/dispatch. Duplicate trả DuplicateEvent cho cả comment/gift/engagement/status; không thêm participant/answer hoặc phát lại routed notification. Identity là first-writer-wins theo platform/event ID, không so receipt timestamp hay payload hash; reconnect time/payload mới vẫn duplicate. Event hợp lệ bị reject do state/window cũng giữ claim. Malformed/overflow chưa dispatch không claim; store lỗi giữ queue/stamp để retry và propagate có context. Network event phải qua ingestion; admit_answer là primitive volatile cho trusted owner.

Crash trước claim commit rollback; crash sau claim trước admission giữ tombstone nhưng có thể mất answer volatile. Không tự resume/score vòng dở từ buffer rỗng, chỉ safe skip/abort. Full recovery là 03.05, không tuyên bố exactly-once scoring.

## Expiration

Không TTL/LRU giữa active/paused session. Command receipts và event identities giữ đến khi owner terminal session bị retention purge hoặc manual delete/reset. Dùng policy completed-session đã có: mặc định 720 giờ, 0 là hết hạn ngay tại cutoff; FK cascade xóa đồng thời journals/identities/final snapshot. Không xóa riêng receipt làm mất replay. Sau khi owner bị xóa, identity được phép dùng lại; caller phải sinh ID đủ duy nhất cho event/command mới.

## Kết quả nghiệm thu

11 SQLite integration tests mới kiểm reconnect với timestamp/payload khác không chấm trùng, restart/skip/new session giữ identity, cross-platform key, stale writer, SQL failure giữ queue/retry, concurrent claim một winner, guarded command/namespace/session expected_state, retention giữ live và xóa terminal cùng receipts, process-exit trước commit rollback và crash sau claim không admission lại. Ingestion fixture suite kiểm duplicate cho đủ 8 event types.

40 test Engine, 100 test SQLite và 298 test Rust workspace đạt; fmt/Clippy all-targets/all-features `-D warnings` sạch. Không thêm dependency/public contract/migration. Quyết định: [ADR 0016](../../../docs/decisions/0016-durable-event-idempotency.md). Tiếp theo: [03.05 Snapshot/recovery](./05-recovery.md).

## Tài liệu liên quan

- [Game Engine plan](../PLAN.md)
- [Game Command contract](../../../contracts/plans/02-game-command.md)
- [Coding standards](../../../docs/standards/CODING_STANDARDS.md)
