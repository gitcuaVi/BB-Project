# Game Engine

03.01–03.05 cung cấp owner cho state phiên/vòng, participant registry, monotonic deadline, Domain scoring, voice job/ack/timeout, bounded PlatformEvent ingestion, durable event dedup/command receipt registry và explicit safe recovery. Core hoàn tất; tiếp theo Local API 05.01.

## Session lifecycle

`SessionEngine::restore(store)` là entry point cho startup có snapshot/replay/diagnostics. `open(store)` vẫn đọc lifecycle/round journals trực tiếp cho caller không cần periodic checkpoint/fallback report. Cả hai không tự emit transition hoặc resume timer/audio. Chưa có phiên được biểu diễn bằng None; các state active/paused/completed/aborted khớp contract v1.

`execute(SessionCommand, SessionTime)` nhận UTC milliseconds do application cấp phục vụ audit. Start load đúng game pack/version ready, validate enabled questions và pin metadata; Engine cấp SessionId từ opaque Start command_id. Đây là ID nghiệp vụ, không phải secret/auth token. Cache readiness không thay thế signature/entitlement/preflight của sync/application owner.

Pause chỉ từ active, Resume chỉ từ paused, Complete/Abort từ active hoặc paused. Pause/Complete chỉ được phép khi round idle/showing_result. Abort luôn được phép: vòng chưa chốt bị stop không award, vòng đã chốt giữ điểm và cancel voice; round stop/lifecycle/final snapshot cùng transaction. Terminal không chuyển tiếp, có thể Start phiên mới sau đó. Complete có thể kết thúc khi chưa chạy câu nào. Abort reason chỉ có operator_requested/recovery_terminated như contract. Tất cả transition được persist trước khi state in-memory đổi; store lỗi trả typed error và giữ state cũ.

Command retry dùng cùng command_id/nội dung. `SessionOutcome.was_replayed` báo receipt cũ để consumer không emit lại; cùng ID khác nội dung là conflict. Retry cũ không rollback state mới hoặc xóa volatile registry. CAS revision và database guard chặn stale/concurrent writer; app vẫn cần một Engine owner trên persistence worker.

## Participants và views

`record_participant(&Participant)` active-only, idempotent theo (platform,user_id), giữ join order và cập nhật tên/avatar qua Domain Leaderboard. Max 10000 người; Domain scoring là nguồn cộng điểm. Registration sau checkpoint cuối còn ở memory; round/lifecycle transition và periodic schedule checkpoint registry. Durable event identity không chứa raw answer để replay.

`snapshot()` trả bản sao chỉ đọc của state đã quyết định, pinned pack, round cursor/state và leaderboard/registry hiện tại; terminal session hiển thị round_state idle. `session_view()` cho Local API đọc metadata và bảng xếp hạng hiện tại qua tham chiếu. `round_view()` trả allowlist câu hỏi/timer/result, ẩn answer/explanation trước announcing, không trả raw answers. Không serialize RoundCheckpoint nội bộ ra frontend vì có Question chứa đáp án. Local API 05 dựng GameSnapshot v1 cho overlay; UI không tự chuyển state hoặc tính điểm. Event replay kiểm revision/cursor, transition, pin, registry và terminal metadata; deserialize checkpoint validate lại Domain invariants.

## Round runtime

`execute_round(command, clock, timing)` nhận Prepare/Start/Close/Skip/CancelVoice/ReplayVoice có command_id/session_id và target round. Prepare chọn câu enabled chưa dùng của pinned package; round ID lấy từ Prepare command_id. Skip tiêu thụ câu/round number nhưng không tạo result/award; không skip vòng đã chốt. Tối đa 500 vòng, hết câu trả lỗi thay vì tự kết thúc phiên.

`RoundClock` do worker inject với clock epoch và monotonic milliseconds; không dùng UTC/client time cho xếp hạng. `RoundTiming::standard()` cung cấp countdown 3000 ms và voice timeout 15000 ms qua validation. `poll_round(clock)` tối đa một transition: countdown → accepting_answers → scoring → announcing → showing_result. Worker gọi lại khi cần, core không tạo thread/timer nền. Poll trễ không kéo dài cửa sổ; auto-close chỉ khi now > accept_until vì Domain chấp nhận answer tại đúng deadline. Manual close không đổi duration dùng tính speed bonus. Chặn clock chạy lùi và epoch khác giữa vòng; epoch mới chỉ sau khi vòng kết thúc.

`admit_answer(answer, epoch)` là primitive typed/volatile cho trusted owner, active/accepting-only, kiểm round/epoch/window, buffer tối đa 10000 và dedup platform/event ID trong vòng. Network event phải qua ingestion/durable claim. Raw text chỉ giữ trong memory; không ghi SQLite. Domain `score_round` quyết định đúng/sai/nhanh nhất. Commit lỗi giữ state/buffer để retry; chỉ publish result sau khi settlement/leaderboard/receipt/voice job/audit cùng commit.

`finish_round_voice(job, status, clock)` nhận completed/failed/cancelled; job stale hoặc callback trùng không đổi state/result. Timeout do Engine poll quyết định; ack đến sau deadline cũng thành timed_out. ReplayVoice chỉ từ showing_result, tạo job ID bằng command ID với deadline mới, giữ nguyên result/score; retry durable không enqueue thêm. Job đầu vẫn dùng round ID, callback phải dùng current voice_job_id. Voice core chỉ quản lý job/status, TTS/audio thuộc module 10. Xem [03.07](./plans/07-voice-replay.md).

Mở lại vòng unfinished đánh dấu `needs_round_recovery()`: không tự resume timer/audio hoặc chấm từ buffer rỗng. `round_view()`/poll bị chặn cho đến Continue hoặc safely terminate; Skip/Abort vẫn là primitive an toàn. Idle/showing_result đọc lại được. Xem [transition table và overlay behavior](./plans/02-round-state.md), [ADR 0014](../../docs/decisions/0014-round-runtime-monotonic.md).

## Event ingestion

`EventIngestion` nhận JSON PlatformEvent v1 qua common validator của Connector Core, gắn session/platform/room/clock epoch. Worker đóng `IngressStamp` ngay khi nhận, trước parse/queue; wire local timestamp không được tin cậy. Payload tối đa 16 KiB, FIFO tối đa 4096 event; full queue drop newest và trả Backpressure để caller giảm intake/drain. Retry dùng original stamp trước receipt mới hơn; không tạo retry buffer không giới hạn.

`drain_and_poll(&mut engine, clock, budget)` xử lý bounded batch, mở countdown theo receipt time và chỉ poll close/score/voice khi hết backlog. Worker dùng một owner cho ingress/commands/poll; không poll riêng vượt các answer đang chờ. Comment capture round ID khi enqueue để không chuyển sang vòng sau; dispatch dùng Domain AnswerEvent và giữ receipt time để tính điểm. Gift/engagement chỉ đăng ký participant, không award; status trả health informational, không chuyển game state.

Quarantine tối đa 128 mã lỗi, không raw payload; extensions bị bỏ và Debug không lộ raw text/identity. Metrics gồm queued/accepted/rejected/dropped/duplicate, quarantine eviction và high watermark, counters saturating. RoutedEvent là telemetry/kết quả xử lý, không phải durable effect. `process_next` trả Result để propagate store errors; lỗi claim giữ event trong queue. Xem [03.03](./plans/03-event-ingestion.md), [ADR 0015](../../docs/decisions/0015-bounded-event-ingestion.md).

## Command và event idempotency

`registered_command(id)` tra accepted receipt đã commit trong session/round journal. Retry cùng command và guard trả receipt gốc trước khi kiểm current state/time; không rollback live state. `execute_round_checked(command, expected_round_state, clock, timing)` reject expected state sai và đưa guard vào fingerprint/replay; `execute_round` dùng guard None. Session command giữ expected SessionState. Internal APIs cache accepted transitions; wire GameCommand/GameCommandResult, actor/auth và rejected result cache thuộc Local API 05.

`EventDedupStore` claim metadata allowlist trước ingestion dispatch. SQLite dùng unique `(platform,event_id)` hiện có, guard lifecycle/round cursor trong IMMEDIATE transaction. Reconnect timestamp/payload mới vẫn DuplicateEvent; không admission/participant/status/gift notification lần nữa. Không lưu raw text, user metadata hoặc payload hash. Mỗi platform có namespace ID riêng.

Không TTL giữa active/paused; receipt/identity giữ đến khi terminal owner session bị retention purge/manual delete/reset, cascade đồng thời với journals. Mặc định giữ lịch sử terminal 720 giờ; sau khi owner bị xóa, ID có thể dùng lại. Claim và memory admission không nguyên tử với nhau: crash sau claim có thể mất answer chưa chấm. Queue/answer buffer còn volatile; Continue bỏ vòng chưa chốt và giữ điểm đã commit. Xem [03.04](./plans/04-command-idempotency.md), [ADR 0016](../../docs/decisions/0016-durable-event-idempotency.md).

## Snapshot và safe recovery

`restore(store)` trả `(engine, optional_report)`. Report nội bộ có snapshot đã chọn, rejected snapshot number/reason và số tail transitions replay. Reader kiểm authoritative journals/projections rồi chọn snapshot mới nhất hợp lệ; fallback bản cũ hoặc full journal. Causal replay dùng lifecycle revision/round sequence, không dùng UTC/epoch cũ để ghép stream. Snapshot hợp lệ không che journal bị thiếu/hỏng; lỗi I/O propagate.

`checkpoint_runtime()` ghi snapshot registry/state hiện tại. Worker dùng `CheckpointSchedule::new(interval)` (1–60000 ms, ví dụ 5000 ms) và poll với injected clock; lỗi không advance schedule, clock regression/epoch khác bị reject. Migration 6 ghi snapshot mỗi transition trong cùng transaction, periodic head giống nhau không ghi thêm. Không serialize raw answers hoặc ingress queue; schema/version/checksum và giới hạn 16 MiB được kiểm tra.

`continue_recovered(command_id)` ghi receipt RoundStopped/RecoveryContinued: vòng chưa chốt về idle skipped không award, announcing đã có result về showing_result/cancelled voice và giữ điểm. Không mở lại cửa sổ bị gián đoạn hoặc phát audio cũ. Idle/showing_result không cần transition; paused cần Resume riêng. `terminate_recovered(command_id, time)` Abort với recovery_terminated và atomic final/runtime snapshot. Hai lựa chọn idempotent, không chạy chỉ vì restore.

RuntimeSnapshot/RuntimeRecoveryReport chứa Question/answer, chỉ dùng nội bộ; Local API/Studio phải dựng recovery notice bằng allowlist. Sau Continue dùng RoundView bình thường, UI chỉ render Engine state. Raw input sau crash không khôi phục, legacy/corrupt journals bị fail closed. Xem [03.05](./plans/05-recovery.md), [ADR 0017](../../docs/decisions/0017-runtime-snapshot-recovery.md).

## Persistence port

`SessionStore` và `RoundStore` nằm ở Engine. SQLite adapter phụ thuộc Engine và implement port; Engine dùng Domain/Connector Core/serde/serde_json, không import SQLite. Port load ready pack/open lifecycle/round checkpoint, lookup durable command và commit atomic event/projection/result/final snapshot. `into_store()` dành cho teardown/reopen; không public mutable access tới store khi Engine đang sở hữu state.

SQLite migration 4 thêm `session_audit` và `session_final_snapshots`; migration 5 thêm `round_audit`. Lifecycle revision, round sequence và settlement event_log 02.03 có cursor riêng; load merge round checkpoint mới hơn lifecycle snapshot, CAS chặn stale owner. Optional/default round fields giữ tương thích snapshot v1 cũ. Mỗi payload tối đa 16 MiB, checksum SHA-256 và internal schema version 1. Reader validate journal, SQL projection/result/voice và final snapshot, không bỏ event lỗi. Retention/manual delete/reset cascade cả audit/final; history export 02.04 vẫn là profile settled results, chưa bao gồm control/round audit hoặc raw buffer.

Legacy unfinished session không có lifecycle audit làm Engine open/restore thất bại; không tự coi dữ liệu thiếu là phiên mới. Corrupt/missing final snapshot cũng bị từ chối khi đọc receipt/history tương ứng. Không có tự động sửa legacy/corrupt history; repair/support workflow nằm ngoài core work package này.

## Validation và dependency

40 test Engine (lifecycle replay 250 seed, round replay 200 seed và 15 ingestion integration tests), 117 test SQLite gồm 13 lifecycle, 16 round, 11 idempotency và 17 runtime recovery adapter tests. Tổng Rust workspace 315 test đạt; fmt/Clippy all-targets/all-features `-D warnings` sạch. CI Rust hiện có chạy cùng checks.

Dependency: `live-quiz-domain` cho rules/registry/value objects, `serde` cho typed internal snapshots/events. 03.03 thêm `live-quiz-connector-core` để dùng chung validator/type PlatformEvent và chuyển `serde_json` sang runtime để decode contract JSON; không thêm external crate/version. SQLite phụ thuộc core Engine để implement port; không có SQL/network SDK dependency vào Domain/Engine. Xem ADR 0013–0015.

## Tài liệu liên quan

- [Module plan](./PLAN.md)
- [03.01 Session state](./plans/01-session-state.md)
- [03.02 Round state](./plans/02-round-state.md)
- [ADR 0013](../../docs/decisions/0013-session-lifecycle-engine.md)
- [SQLite](../persistence-sqlite/README.md)
- [Module dependencies](../../docs/architecture/MODULE_DEPENDENCIES.md)
