# 0014 — Round runtime, monotonic deadline và atomic settlement

## Context

03.02 cần runtime vòng thuộc cùng owner SessionEngine, không đưa timer/scoring vào UI. Domain nhận đáp án trong cửa sổ inclusive. Lifecycle 03.01 và settlement 02.03 đã có journal riêng, cần liên kết mà không sửa migration/receipt cũ.

## Decision

- SessionEngine sở hữu round checkpoint, buffer đáp án và leaderboard; RoundStore port ở core, SQLite implement. Không thêm external dependency. Platform queue/durable ingestion thuộc 03.03, voice generation/playback thuộc 10.
- Prepare → preparing; Start → countdown; poll tới countdown deadline → accepting_answers; poll vượt answer deadline hoặc Close → scoring; poll scoring → announcing và commit Domain result; voice done/failure/cancel/timeout → showing_result. Skip trước settlement → idle, không result/award; không skip vòng đã chốt.
- Countdown mặc định 3000 ms, voice timeout 15000 ms, có timing object validate. Open/close window được tính từ lịch đã pin, poll trễ không kéo dài cửa sổ. Domain giữ inclusive accept_until, auto close chỉ khi now > accept_until. Manual close chỉ chặn receipt sau close; speed bonus vẫn dùng duration gốc.
- Clock được inject kèm clock_epoch_id; không dùng UTC/client time cho deadline/ranking, không serialize Instant. Chặn epoch khác và monotonic regression. Tick/callback là idempotent, stale voice job không đổi state/result.
- Raw AnswerEvent chỉ buffer memory, bounded 10000, idempotent theo platform/event ID và kiểm state/window/round/epoch. Domain score_round quyết định đúng/sai/nhanh nhất; không persistence raw text. Ingestion bền vững, reconnect và queue policy thuộc 03.03.
- Migration 5 thêm round_audit có sequence theo session, typed event/checksum/receipt. Round projection, scored result + leaderboard + settlement receipt, voice job và round audit commit cùng IMMEDIATE transaction. Refactor 02.02 writer để tái sử dụng transaction, giữ format 02.03.
- Lifecycle snapshot thêm optional round_sequence/round_state, bỏ field khi mặc định để đọc v1 cũ. Lifecycle checkpoint ghi nhận head round, round event ghi lifecycle revision; CAS cả hai để tránh stale owner. Load merge round checkpoint mới hơn lifecycle snapshot; không dùng UTC sắp xếp hai stream.
- Pause/Complete chỉ ở idle/showing_result để không freeze/reset cửa sổ giữa vòng ở 03.02. Abort luôn được phép: Engine tạo round stop/skip và adapter commit cùng lifecycle audit/final snapshot. Vòng đã scored giữ điểm; abort đang announcing cancel voice, không chấm lại.
- Prepare chọn câu enabled chưa sử dụng trong package đã pin; skip tiêu thụ câu/round number nhưng không thêm applied_round_id/result. Round ID deterministic từ Prepare command_id. Quá 500 vòng hoặc hết câu thì reject, không tự CompleteSession.
- Mở lại unfinished round không tự resume/countdown/score từ buffer rỗng: recovery-required, chỉ skip/abort an toàn. Showing_result/idle có thể đọc lại; tiếp tục vòng dở đầy đủ thuộc 03.05.
- UI nhận RoundView allowlist không answer/explanation trước announcing; không gửi RoundCheckpoint nội bộ (có Question) ra frontend. Local API/wire mapping 05 sẽ dựng GameSnapshot contract; public schemas/generated types không thay đổi trong 03.02.

## Alternatives

- Tính deadline lúc poll nhận callback: kéo dài vòng khi worker trễ.
- Auto close tại equality: mất đáp án đúng tại accept_until đã được Domain chấp nhận.
- Commit result trước/sau audit ở transaction khác: crash tạo half-result hoặc cộng trùng.
- Resume vòng sau restart với buffer rỗng: có thể mất người thắng đã nhận trước crash.

## Consequences

- Worker/app gọi poll, không có thread/timer nền không kiểm soát trong core.
- Vòng còn buffer volatile; 03.02 không thay thế durability/replay ingestion của 03.03–03.05.
- Session/round checkpoints và settlement stream có causal cursor riêng; schema nội bộ giữ compatibility với lịch sử 03.01 và 02.03.

## Status

Accepted (2026-11-16, work package 03.02).

## Tài liệu liên quan

- [03.02](../../crates/game-engine/plans/02-round-state.md)
- [ADR 0013](./0013-session-lifecycle-engine.md)
- [ADR 0011](./0011-settled-session-recovery.md)
- [Functional flows](../architecture/FUNCTIONAL_FLOWS.md)
