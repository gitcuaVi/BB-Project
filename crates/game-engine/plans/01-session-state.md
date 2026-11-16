# 03.01 — Session state machine

## Công việc

- [x] Định nghĩa SessionState và transition table.
- [x] Start/pause/resume/complete/abort.
- [x] Pin game pack version khi start.
- [x] Quản lý participant registry và leaderboard.
- [x] Emit session domain events.

## Nghiệm thu

- Không start hai session đồng thời trong một runtime.
- Abort luôn tạo final snapshot và audit event.

## Phạm vi triển khai

- Crate Engine sở hữu lifecycle/registry; `SessionStore` phía core và SQLite adapter lưu metadata/audit/final snapshot nguyên tử. Format nội bộ và migration mới, không thay public contract/generated SDK.
- Chỉ state phiên và round_state idle, chưa có round/timer/scoring/voice runtime. Registration idempotent theo participant key, checkpoint tại lifecycle transition; ingestion bền vững/periodic checkpoint thuộc 03.03–03.05.
- Command receipt tối thiểu cho các control lifecycle; registry tổng quát và wire adapter thuộc 03.04/05. Engine load lifecycle không tự resume timer/audio.
- Test transition table, reject/conflict/retry, pin, two-runtime concurrency, store failure, audit replay/restart, checksum/final snapshot, SQL rollback/crash, retention cascade và contract vocabulary.
- Dependency và quyết định: [ADR 0013](../../../docs/decisions/0013-session-lifecycle-engine.md).

## Transition table

| State trước | Command | State sau | Event | Final snapshot |
|---|---|---|---|---|
| Không có phiên hoặc phiên trước terminal | Start | active (ID mới từ command_id) | session_started | Không |
| active | Pause | paused | session_paused | Không |
| paused | Resume | active | session_resumed | Không |
| active hoặc paused | Complete | completed | session_completed | Có |
| active hoặc paused | Abort | aborted | session_aborted, reason_code theo contract | Có |
| active hoặc paused | Start khác | Reject session_in_use | Không | Không |
| completed hoặc aborted | Pause/Resume/Complete/Abort mới | Reject invalid_transition | Không | Không |
| Mọi state | Retry cùng command_id và nội dung | Trả receipt gốc, không rollback state mới hơn | Không emit lại (`was_replayed`) | Không ghi lại |

Các tổ hợp khác bị từ chối. expected_state chỉ kiểm session trong internal command 03.01; full GameState/actor/wire mapping nằm ở 03.04/05. UTC chỉ audit, revision quyết định ordering. Complete có thể kết thúc sớm/khi chưa có câu nào, không tự tạo điểm.

## Overlay behavior

- Chưa có Local API stream; overlay vẫn chạy fixture v1. Không thêm UI transition/scoring/timer.
- Snapshot phiên 03.01 chỉ có round_state idle, chưa có round đang chạy: active/idle hiển thị waiting; paused hiển thị pause indicator; completed/aborted dùng final view. Local API 05 sẽ dựng GameSnapshot contract từ Engine và Domain view.
- Registry/leaderboard chỉ Engine mutate, tên/avatar vẫn untrusted và cần escape/sanitize bởi consumer như chuẩn hiện hành.

## Kết quả

- `SessionEngine<SessionStore>` là owner, không import database/UI/network. Pin identity/version/title/question count từ cache ready, adapter recheck pin trong transaction để chặn TOCTOU trước Start. SessionId do Engine suy ra từ Start command_id; không thay contract hoặc thêm UUID dependency.
- Persist metadata/audit/checksummed final snapshot dưới IMMEDIATE, rồi mới publish state in-memory. Abort và Complete luôn có final snapshot kể cả zero-round; failed write không đổi Engine state. DB single-open-session guard và CAS revision chặn concurrent/stale writers.
- Lifecycle audit riêng với revision/checksum/version và validate state/pin/registry; replay về snapshot mới nhất. Constructor load unfinished lifecycle mà không emit event hoặc resume timer/audio. Legacy unfinished session không có audit bị từ chối, không tự dựng lịch sử giả.
- Registry idempotent theo platform/user ID, giữ join order và cập nhật tên/avatar; active-only, max 10000 participants. Không có API cộng điểm trong 03.01. Registration chỉ được checkpoint khi có lifecycle transition; retry không làm mất volatile registry.
- Durable command receipt trước kiểm state. Concurrent retry với receive time khác nhau trả một event gốc và đúng `was_replayed`; cached receipt cũ không rollback session mới. Registry đầy đủ cho mọi game command/expiration policy vẫn thuộc 03.04.
- 12 test Engine, gồm transition table exhaustive, commit failure, identity/retry/replay và 250 seed; 13 test SQLite lifecycle gồm concurrent starts/retries, stale Engine, audit/final corruption, migration rollback, privacy cascade, SQL fault và process exit tại ba điểm giữa abort.
- Rust workspace 243 test đạt (SQLite 73), fmt/Clippy workspace/all-targets/all-features `-D warnings` sạch. CI Rust hiện có chạy crate/test/migration mới qua workspace. Không sửa migration đã phát hành; public schemas/generated SDK không thay đổi.

## Tài liệu liên quan

- [Game Engine plan](../PLAN.md)
- [Round state](./02-round-state.md)
- [Functional flows](../../../docs/architecture/FUNCTIONAL_FLOWS.md)
