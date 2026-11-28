# Luồng chức năng xuyên module

## 1. Khởi động ứng dụng

```text
Tauri Shell
→ single-instance lock
→ mở credential vault
→ khởi động Rust runtime
→ mở SQLite và chạy migration
→ khôi phục snapshot nếu có
→ start Local API loopback
→ Control UI kết nối WebSocket
→ hiển thị preflight
```

Owner chính: `apps/studio`, `local-api`, `persistence-sqlite`, `game-engine`.

Local API 05.01a đã có bootstrap riêng: acquire OS guard lease → bind 127.0.0.1 preferred/ephemeral port → publish readable host/port/pid metadata → serve health/readiness và production overlay tại /overlay/. Readiness mặc định false, application preflight quyết định; CLI chưa nối Engine. Graceful shutdown reset readiness/clear metadata/thả lease, process-kill được OS release lock. Host/Origin guard và CSP đã có; token/role auth chưa triển khai. Xem [ADR 0018](../decisions/0018-loopback-bootstrap.md).

05.01b đã nối /avatar?src: validate HTTPS/public DNS → pin địa chỉ cho TLS/no redirect → stream tối đa 512 KiB → decode PNG/JPEG/WebP với dimensions limit → re-encode PNG → bounded memory cache → Overlay render same-origin image. Deadline 2 giây, tối đa 2 misses concurrent; source lỗi dùng fallback chữ cái hiện có. Không chuyển credentials của caller hoặc log source URL, không ghi SQLite. Audio vẫn 503 chờ contract 10.04. Xem [ADR 0019](../decisions/0019-bounded-avatar-proxy.md).

## 2. Đồng bộ bộ câu hỏi

Streamer đăng nhập trang quản lý tài khoản và lấy mã kích hoạt. Cửa sổ Studio gửi mã một lần và tên thiết bị cho Rust, Rust đổi mã ở Cloud API và lưu cặp token theo Cloud origin trong Windows Credential Manager. [08.02d](../../apps/studio/plans/02d-device-activation-desktop.md)

```text
Studio → Cloud catalog changes(cursor)
Cloud → thay đổi từng version và metadata manifest
SQLite → commit thay đổi catalog cùng cursor của thiết bị
Studio → download package/assets
Studio runtime → verify checksum/signature
Persistence → transaction activate package
Studio → cập nhật catalog local
```

Không được activate package thiếu hoặc sửa published version.

Gói đủ dữ liệu được ghi trong một transaction SQLite. Engine đọc từng version qua repository hiện tại. Retry của version đã lưu giữ nguyên trạng thái vòng đời. [08.02f](../../apps/studio/plans/02f-verified-package-cache.md)

Catalog giữ dấu thu hồi trước hoặc sau khi tải. SQLite từ chối commit từ cursor đã cũ và kiểm dấu thu hồi lại lúc ghi gói. [08.02i](../../apps/studio/plans/02i-catalog-checkpoint.md)

## 3. Bắt đầu phiên live

```text
Control UI → StartSession command
Local API → authenticate + validate
Studio preflight → Local API kiểm readiness cho lệnh mới
Game Engine → pin content version
Game Engine → persist SessionStarted
Game Engine → emit snapshot
Overlay → render waiting/preparing
```

Cloud không nằm trên đường start nếu entitlement/cache còn hợp lệ.

Studio dùng checklist để công bố `/ready` và chặn `start_session` mới khi thiếu điều kiện. Local API kiểm trên Engine worker sau khi tìm receipt, nên khi reconnect, cùng `command_id` đã commit vẫn trả kết quả gốc. Engine kiểm đúng phiên bản pack và pin trong transaction. [08.02b](../../apps/studio/plans/02b-start-session-preflight.md)

03.01 triển khai session lifecycle qua `SessionEngine` và core port `SessionStore`: không có phiên → active, active → paused, paused → active, active/paused → completed hoặc aborted. Adapter kiểm single-open-session và pinned ready pack trong transaction; metadata/audit/final snapshot commit thành công trước khi Engine publish state. Abort/Complete có final snapshot ngay cả zero-round, retry trả receipt gốc và không emit lại. UTC chỉ audit; revision giữ ordering. Xem [transition table và overlay behavior](../../crates/game-engine/plans/01-session-state.md).

Lifecycle load sau restart chỉ dựng lại phiên/registry đã checkpoint; không tự tiếp tục vòng/timer/audio. Registration giữa transition còn volatile ở 03.01; durable ingestion và recovery vòng đang chạy nằm ở 03.03–03.05. Local API/overlay integration chưa triển khai, overlay hiện dùng fixture.

## 4. Chạy một vòng

```text
PrepareRound
→ load question/assets
→ COUNTDOWN
→ ACCEPTING_ANSWERS với monotonic deadline
→ platform comments đi vào connector
→ Connector Core tạo PlatformEvent
→ Game Engine deduplicate và kiểm tra state/time
→ Domain normalize (trim, NFC, chữ hoa Unicode; quy tắc tại kế hoạch tổng mục 8.1) + score
→ deadline đóng vòng
→ commit RoundResult + leaderboard
→ ANNOUNCING
→ SHOWING_RESULT
→ next round
```

Game Engine là owner của mọi transition. Core 03.02 đã triển khai Prepare → preparing, Start → countdown, worker poll → accepting_answers → scoring → announcing, voice ack/timeout → showing_result. RoundClock được inject với monotonic ms/epoch; mỗi poll tối đa một transition. Poll trễ không kéo dài cửa sổ; answer tại accept_until vẫn hợp lệ nên auto-close chỉ khi now > accept_until. Manual Close không đổi duration dùng tính speed bonus; Skip trước settlement không cộng điểm và tiêu thụ câu.

Domain quyết định đúng/sai/nhanh nhất từ AnswerEvent typed trong buffer tối đa 10000. Round projection/result/leaderboard/receipt/voice job/audit cùng transaction, sau commit mới publish. Không ghi raw answer vào SQLite. Common ingestion/durable dedup đã triển khai ở 03.03–03.04; connector network, Local API mapping 05 và audio runtime 10 chưa tích hợp. Pause/Complete chỉ khi idle/showing_result; Abort stop vòng và lifecycle/final snapshot nguyên tử, giữ điểm đã chốt. Restart vòng dở chỉ safe skip/abort, không tự resume timer/audio hoặc chấm từ buffer rỗng. Xem [03.02 transition table và overlay behavior](../../crates/game-engine/plans/02-round-state.md).

## 5. Nhận bình luận

```text
Platform API
→ platform-specific parser
→ validate size/required fields
→ normalize identity/event ID
→ PlatformEvent contract
→ bounded ingestion queue
→ event dedup
→ first-answer policy
→ domain scoring
→ persistence + overlay delta
```

Thứ tự thắng dựa trên thời điểm local nhận event, không dựa trên UI timestamp.

03.03 đã triển khai common PlatformEvent JSON validation, bounded FIFO gắn session/platform/room/epoch và local receive stamp trước parse/queue. Payload tối đa 16 KiB, queue tối đa 4096; overflow drop newest trả Backpressure để worker giảm intake, quarantine tối đa 128 mã lỗi không raw payload. Metrics accepted/rejected/dropped/duplicate và high watermark không có identity labels.

Worker drain theo budget, mở countdown bằng receipt time và chỉ poll đóng/chấm vòng khi queue hết. Comment giữ round ID lúc nhận; stale round/session bị reject. Gift/engagement chỉ đăng ký participant, status chỉ thông báo health, không award hoặc chuyển game state. Retry comment cùng ID/payload/stamp trong vòng không thêm answer; durable dedup/reconnect/expiration thuộc 03.04, unified recovery thuộc 03.05. Queue/answer buffer còn volatile, chưa có connector network/Local API end-to-end. Xem [ADR 0015](../decisions/0015-bounded-event-ingestion.md).

## 6. Công bố kết quả bằng giọng nói

```text
RoundResult + leaderboard + VoiceJob queued + round audit committed atomically
→ Game Engine publish ANNOUNCING
→ sanitize winner display name
→ deterministic announcement template
→ OpenAI adapter tạo audio chunks
→ bounded audio queue
→ Overlay phát audio vào OBS
→ playback acknowledgement
→ VoiceJob completed
→ Game Engine tiếp tục
```

Nếu OpenAI lỗi: local TTS → prerecorded clip → skip voice sau timeout. RoundResult không thay đổi. 03.02 đã có job/status/ack/timeout: stale/duplicate ack không chuyển lại state, ack sau deadline được normalize timed_out kể cả chưa poll. Việc tạo/phát audio và fallback thuộc module 10; UI chỉ render Engine state.

03.06: `cancel_voice` đi qua Engine round command journal, ghi receipt/voice status/checkpoint nguyên tử trước khi dừng queue. Retry sau restart trả duplicate, không tự phát lại audio hoặc dừng voice của vòng mới; ID thay round/expected round state là conflict. Overlay nhận terminal status, dừng audio rồi render showing_result. Xem [ADR 0027](../decisions/0027-durable-voice-cancel-command.md).

03.07: `replay_voice` trên showing_result → Engine ghi VoiceReplayed + job queued mới + receipt/snapshot nguyên tử → announcing với deadline mới → provider/Overlay phát và ACK theo job ID mới → showing_result. RoundResult/leaderboard/cửa sổ đáp án giữ nguyên. Job đầu dùng round ID, replay dùng command ID; ACK lần trước không kết thúc replay. Retry/restart không tự tạo audio; vòng announcing khôi phục vẫn phải xử lý recovery, explicit replay sau đó có thể dùng epoch mới. Xem [ADR 0028](../decisions/0028-durable-voice-replay.md).

05.05: control GET mute state → POST absolute setting với runtime ID/revision → bounded worker áp setting và cancel queue/artifact → Engine callback Cancelled → showing_result, không đổi result/score → WebSocket terminal voice status dừng audio Overlay. Lỗi store không phục hồi queue; callback được thử lại khi poll. Mute chặn generation/playback mới, unmute không phát lại job cũ. Snapshot mới dừng audio/queue cục bộ kể cả khác job ID/null; chỉ playing delta tương lai mới bắt đầu job mới. Setting reset ở runtime mới, còn game recovery vẫn không tự phát audio. Xem [mute contract](../../contracts/events/voice-mute.v1.md), [ADR 0029](../decisions/0029-runtime-voice-mute-control.md).

Contract prerequisite 00.05 đã chốt complete WAV PCM16 mono 24 kHz ≤30 giây và manifest/started-completed-failed ACK. Producer phải ready immutable artifact trước playing delta; authenticated overlay fetch audio bằng derived job path, kiểm manifest/header/bytes/hash rồi báo ACK. Client UTC/elapsed không sửa deadline/result, stale/duplicate/terminal ACK không chuyển job lần hai. Runtime queue/auth/route/Overlay ACK đã có ở 05.01c/07.05/10.04b; endpoint chỉ 503 khi embedding app chưa cắm voice. Windows TTS/fallback 10.05 đã có, browser/OBS audio thật vẫn cần nghiệm thu. Xem [voice playback v1](../../contracts/events/voice-playback.v1.md), [ADR 0020](../decisions/0020-voice-playback-contract.md).

## 7. Overlay reconnect

```text
Overlay mất WebSocket
→ reconnect với token
→ gửi last sequence
→ nếu sequence còn trong buffer: replay delta
→ nếu không: gửi full snapshot
→ Overlay apply atomically
```

Effect/audio completed không được phát lại chỉ vì reconnect.

03.04: ingestion claim platform/event identity bền vững trước dispatch; reconnect với timestamp/payload mới vẫn duplicate, không thêm answer hoặc trả lại gift/status notification. Claim chỉ metadata, CAS lifecycle/round cursor; lỗi store giữ queue/stamp. Identity và accepted command receipts giữ đến khi terminal owner session bị purge/delete, không TTL giữa phiên. Retry command trả accepted receipt gốc trước current-state check; round optimistic guard được persist trong fingerprint. Wire result/auth mapping và rejected result cache thuộc Local API 05.

Claim không khôi phục answer volatile: crash sau claim trước admission có thể mất answer chưa chấm; restart vòng dở không tự score/resume, chỉ safe skip/abort cho đến workflow 03.05. Xem [ADR 0016](../decisions/0016-durable-event-idempotency.md).

## 8. Connector reconnect

```text
Connector disconnected
→ health=degraded/reconnecting
→ exponential backoff
→ resume bằng cursor/token nếu có
→ PlatformEvent đi qua dedup
→ health=connected
```

Nếu nền tảng không đảm bảo resume, UI phải cảnh báo khoảng dữ liệu có thể bị thiếu.

## 9. Crash recovery

```text
Process restart
→ load latest valid snapshot
→ replay event log tail
→ validate invariant
→ phát hiện incomplete session
→ người điều khiển chọn continue/safely terminate
```

Không tự động tiếp tục phát audio cũ sau restart.

03.05 đã có `SessionEngine::restore` qua RuntimeRecoveryStore: trong một read transaction kiểm authoritative journals/projections, chọn runtime snapshot mới nhất hợp lệ và replay causal lifecycle/round tail. Corrupt snapshot có diagnostic và fallback bản cũ/full journal; missing/corrupt journal là lỗi, không bị snapshot che. Transition snapshot ghi cùng transaction, periodic CheckpointSchedule do worker poll với injected monotonic clock; raw answer/queue không serialize.

Continue explicit bỏ vòng preparing/countdown/accepting/scoring chưa chốt về idle skipped, giữ điểm các vòng trước; announcing đã commit về showing_result/cancelled voice giữ nguyên result. Không mở lại cửa sổ hoặc score từ buffer rỗng. Safely terminate là Abort recovery_terminated, atomic round stop/lifecycle/final/runtime snapshot. Cả hai có durable command receipt; restore tự nó không chuyển state/audio. UI/overlay chỉ render quyết định Engine, recovery notice/wire mapping tích hợp ở Local API/Studio sau. Xem [transition table/recovery limits](../../crates/game-engine/plans/05-recovery.md), [ADR 0017](../decisions/0017-runtime-snapshot-recovery.md).

## 10. Kết thúc phiên và báo cáo

```text
CompleteSession command
→ freeze final leaderboard
→ persist SessionCompleted
→ generate local summary
→ idempotent upload cloud khi online
→ retention job xóa phiên đã kết thúc và hết thời gian giữ
```

Local persistence 02.04 không lưu raw chat; raw-comment window mặc định 0 không bật storage. Maintenance batch dùng cutoff UTC được inject, chỉ xóa trọn phiên completed/aborted cùng children và giữ active/paused để không phá recovery. Export lịch sử dùng allowlist và read transaction; manual delete/reset phải chờ Engine kết thúc phiên. Xem [ADR 0012](../decisions/0012-local-retention-privacy.md).

## Tài liệu liên quan

- [Module dependencies](./MODULE_DEPENDENCIES.md)
- [Contract rules](./CONTRACT_RULES.md)
- [Hướng dẫn đọc code](../operations/READING_GUIDE.md)
- [Game Engine plan](../../crates/game-engine/PLAN.md)

