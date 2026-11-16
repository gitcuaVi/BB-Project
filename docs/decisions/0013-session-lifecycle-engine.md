# 0013 — Session lifecycle Engine và durable audit

## Context

03.01 cần một owner cho state phiên, pin version, participant registry và final snapshot khi abort. 02.03 hiện chỉ replay settlement receipts; chưa có round/timer runtime.

## Decision

- `game-engine` phụ thuộc Domain/serde và định nghĩa `SessionStore` port; SQLite adapter implement port, không có dependency từ Engine sang SQLite. Không thêm external crate/version mới.
- State phiên theo contract v1: active, paused, completed, aborted. Chưa có phiên biểu diễn bằng None, không thêm state wire mới. Start chỉ khi không còn active/paused; pause active, resume paused, complete/abort active hoặc paused. Terminal không chuyển tiếp; có thể start phiên mới sau terminal.
- Engine cấp SessionId từ opaque command_id của Start để deterministic/idempotent mà không cần UUID dependency ở 03.01. ID không phải secret; Local API 05 vẫn phải authenticate command. Wire GameCommand adapter/actor validation, round expected_state và registry tổng quát thuộc 03.04/05.
- Start load đúng game_pack_id + published version đã ready từ cache, validate enabled questions và pin package metadata bất biến. Adapter kiểm lại pin trong transaction start; chữ ký/entitlement/preflight vẫn thuộc sync/application owner, không tự xem ready flag là xác minh chữ ký.
- Snapshot/session event là format nội bộ version 1. Mỗi state transition có immutable event kèm snapshot state/registry và checksum. SQLite migration 4 thêm `session_audit` và `session_final_snapshots`, FK cascade theo live_sessions. Stream lifecycle có revision riêng; không chèn lifecycle vào settlement event_log và không đổi format/reducer 02.03.
- Commit session metadata + audit + final snapshot (complete/abort) nguyên tử dưới IMMEDIATE. Engine publish state sau commit; store lỗi thì giữ state cũ. DB guard chặn hai live session kể cả hai Engine instance/connection cạnh tranh; không áp index unique toàn bảng legacy có thể đã có nhiều unfinished rows.
- Control commands có command_id, lookup durable receipt trước kiểm state; retry cùng nội dung trả event gốc, khác nội dung là conflict. CAS revision chặn Engine cũ ghi đè. Receipt hết lifecycle cùng session retention; registry/expiration đầy đủ cho mọi game command thuộc 03.04.
- `record_participant` chỉ ở active, idempotent theo (platform,user_id), cập nhật metadata và join order bằng Domain Leaderboard. Không có API cộng điểm ở 03.01. Tối đa 10000 người để bound registry; transition/final snapshot chứa toàn registry. Registration giữa các transition chỉ trong memory; durable ingestion/scoring và periodic snapshot thuộc 03.02–03.05.
- Mở Engine load/replay lifecycle của phiên unfinished, không emit transition hoặc resume timer/audio. Replay kiểm checksum/version/revision/state/pin/final snapshot. Complete/abort luôn có final snapshot bền vững, kể cả phiên chưa có câu hỏi nào.
- Snapshot lifecycle chỉ có round_state idle và điểm 0 trong 03.01. Overlay đang render fixture v1; Local API 05 sẽ dựng GameSnapshot từ Engine: active/idle là waiting, paused có pause indicator, completed/aborted là final view. Không sửa scoring/timer ở UI.
- UTC milliseconds do application inject chỉ phục vụ audit và retention metadata; ordering dùng revision, không wall clock. Không serialize monotonic instant.

## Alternatives

- Engine import SQLite: đảo dependency adapter/core và khó test commit failure.
- Chèn event chưa có reducer vào settlement log: phá continuity/receipt coverage của 02.03; thống nhất causal ordering giữa round/session sẽ được định nghĩa khi có round runtime và recovery 03.02–03.05.
- Chỉ emit event trong memory: crash có thể mất audit/final abort; không đạt nghiệm thu.
- Ghi full registry mỗi participant: journal tăng bậc hai trước khi có durable ingestion policy; 03.01 chỉ checkpoint ở lifecycle transition.

## Consequences

- Recovery 03.01 là lifecycle replay, không thay workflow tiếp tục vòng dở của 03.05.
- History export 02.04 vẫn là settled history; control audit/volatile participant registry chưa thuộc export profile đó. Deletion/retention cascade cả hai bảng mới, được kiểm integration test.
- Consumer cần một Engine owner; store conflict yêu cầu reload/reconcile, không tự retry candidate cũ.

## Status

Accepted (2026-11-16, work package 03.01).

## Tài liệu liên quan

- [03.01](../../crates/game-engine/plans/01-session-state.md)
- [Module dependencies](../architecture/MODULE_DEPENDENCIES.md)
- [ADR 0011](./0011-settled-session-recovery.md)
- [Game Engine recovery](../../crates/game-engine/plans/05-recovery.md)
