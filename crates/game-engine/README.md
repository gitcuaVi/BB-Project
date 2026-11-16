# Game Engine

03.01 cung cấp owner cho state phiên và participant registry. Round state machine, monotonic deadline, scoring/voice orchestration và event ingestion sẽ được triển khai ở 03.02–03.03; workflow recovery runtime đầy đủ thuộc 03.05.

## Session lifecycle

`SessionEngine::open(store)` đọc lifecycle của phiên active/paused nếu có. Nó không tự emit transition hoặc resume timer/audio. Chưa có phiên được biểu diễn bằng None; các state active/paused/completed/aborted khớp contract v1.

`execute(SessionCommand, SessionTime)` nhận UTC milliseconds do application cấp phục vụ audit. Start load đúng game pack/version ready, validate enabled questions và pin metadata; Engine cấp SessionId từ opaque Start command_id. Đây là ID nghiệp vụ, không phải secret/auth token. Cache readiness không thay thế signature/entitlement/preflight của sync/application owner.

Pause chỉ từ active, Resume chỉ từ paused, Complete/Abort từ active hoặc paused. Terminal không chuyển tiếp, có thể Start phiên mới sau đó. Complete có thể kết thúc khi chưa chạy câu nào. Abort reason chỉ có operator_requested/recovery_terminated như contract. Tất cả transition được persist trước khi state in-memory đổi; store lỗi trả typed error và giữ state cũ.

Command retry dùng cùng command_id/nội dung. `SessionOutcome.was_replayed` báo receipt cũ để consumer không emit lại; cùng ID khác nội dung là conflict. Retry cũ không rollback state mới hoặc xóa volatile registry. CAS revision và database guard chặn stale/concurrent writer; app vẫn cần một Engine owner trên persistence worker.

## Participants và views

`record_participant(&Participant)` active-only, idempotent theo (platform,user_id), giữ join order và cập nhật tên/avatar qua Domain Leaderboard. Max 10000 người, không có API cộng điểm trong 03.01. Registration giữa hai lifecycle transition chỉ ở memory; transition/final snapshot checkpoint toàn registry. Durable comment ingestion/scoring và periodic snapshots thuộc 03.02–03.05.

`snapshot()` trả bản sao chỉ đọc của state đã quyết định, pinned pack và leaderboard/registry hiện tại. round_state luôn idle trong 03.01. Local API 05 dựng GameSnapshot v1 cho overlay; UI không tự chuyển state hoặc tính điểm. `SessionEvent::validate_after` kiểm replay revision, transition, pin, registry và terminal metadata; deserialize snapshot validate lại Domain invariants.

## Persistence port

`SessionStore` nằm ở Engine. SQLite adapter phụ thuộc Engine và implement port; Engine chỉ phụ thuộc Domain/serde. Port load ready pack/open lifecycle, lookup durable command và commit atomic metadata/audit/final snapshot. `into_store()` dành cho teardown/reopen; không public mutable access tới store khi Engine đang sở hữu state.

SQLite migration 4 thêm `session_audit` và `session_final_snapshots`; lifecycle revision tách khỏi settlement `event_log` 02.03. Mỗi payload tối đa 16 MiB, checksum SHA-256 và internal schema version 1. Reader validate toàn lifecycle, SQL projection và final snapshot, không bỏ event lỗi. Unified round/session recovery sẽ được định nghĩa khi có round runtime. Retention/manual delete/reset cascade cả audit/final; history export 02.04 vẫn là profile settled results, chưa bao gồm control audit/volatile registry.

Legacy unfinished session không có lifecycle audit làm Engine open thất bại; không tự coi dữ liệu thiếu là phiên mới. Corrupt/missing final snapshot cũng bị từ chối khi đọc receipt/history tương ứng. Chưa có workflow UI sửa/terminate legacy session; owner của workflow đó là 03.05/Studio.

## Validation và dependency

12 test Engine (gồm property replay 250 seed), 13 SQLite integration tests cho lifecycle. Tổng Rust workspace 243 test đạt; fmt/Clippy all-targets/all-features `-D warnings` sạch. CI Rust hiện có chạy cùng checks.

Dependency mới: `live-quiz-domain` cho rules/registry/value objects, `serde` cho typed internal snapshots/events, `serde_json` chỉ test. SQLite thêm dependency vào core Engine để implement port. Không thêm external crate/version mới hoặc SQL dependency vào Domain/Engine. Xem ADR 0013.

## Tài liệu liên quan

- [Module plan](./PLAN.md)
- [03.01 Session state](./plans/01-session-state.md)
- [03.02 Round state](./plans/02-round-state.md)
- [ADR 0013](../../docs/decisions/0013-session-lifecycle-engine.md)
- [SQLite](../persistence-sqlite/README.md)
- [Module dependencies](../../docs/architecture/MODULE_DEPENDENCIES.md)
