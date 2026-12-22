# Module plan: Local API

## Mục tiêu

Phục vụ Control UI và OBS Overlay qua HTTP/WebSocket chỉ trên loopback.

## Work packages

### 05.01 — Server bootstrap

- [x] Axum server bind `127.0.0.1`.
- [x] Port selection và lock file.
- [x] Health/readiness endpoints.
- [x] Graceful shutdown.
- [x] Phục vụ overlay build tại `/overlay/`, kèm header CSP giống `apps/overlay/index.html`.
- [x] Avatar proxy `GET /avatar?src=<https-url>` cho Overlay (07.04): chỉ https, giới hạn kích thước và định dạng ảnh, có cache, timeout.
- [x] Route audio voice `GET /voice/{job_key}` cho Overlay (07.05), theo contract00.05/10.04; job_key là canonical base64url của UTF-8 opaque voice_job_id.
- [x] Ảnh câu hỏi `GET /assets/{asset_id}` cho Overlay (07.03), chỉ từ gói của phiên đang mở.

05.01 đang thực hiện. [05.01a — Bootstrap và overlay](./plans/01a-bootstrap-overlay.md) đã hoàn tất: runnable Axum binary/library, OS guard lease và readable discovery metadata trên Windows, HTTP health/readiness, graceful shutdown và bounded overlay assets/CSP. 8 integration tests, 323 test Rust workspace đạt; fmt/Clippy sạch. Dependency mới Axum/Tokio/fs2 chỉ trong Local API; xem [ADR 0018](../../docs/decisions/0018-loopback-bootstrap.md).

[05.01b — Avatar proxy](./plans/01b-avatar-proxy.md) hoàn tất: HTTPS public-address/DNS-pinning policy, no redirects/proxy/credentials, bounded raster decode/re-encode PNG, memory cache, deadline và concurrency backpressure. Thêm 13 tests; Local API 21 tests, Rust workspace 336 tests đạt, fmt/Clippy sạch. Dependency mới Reqwest/Rustls và image chỉ trong adapter; xem [ADR 0019](../../docs/decisions/0019-bounded-avatar-proxy.md).

[05.01c — Voice artifact serving](./plans/01c-voice-artifact-serving.md) hoàn tất (2026-11-21).

- GET/HEAD `/voice/{job_key}` và `/voice/{job_key}/manifest`, POST `/voice/{job_key}/ack` theo [contract 00.05](../../contracts/plans/05-voice-playback.md) và [OpenAPI local voice](../../contracts/openapi/local-voice.v1.openapi.json).
- Ba port non-blocking: `OverlayAuthenticator` (05.02), `VoiceArtifactSource` (10.04), `PlaybackAckSink`. Thiếu `VoicePlayback` thì mọi `/voice/*` trả 503 (fail closed).
- WAV được kiểm canonical header trước khi serve; manifest suy ra từ bytes. ACK được kiểm boundary và dedup bounded.
- Thêm 11 test: Local API 32 test, Rust workspace 347 test đạt; fmt/Clippy sạch. Xem [ADR 0021](../../docs/decisions/0021-voice-artifact-serving.md).

[05.01d — Ảnh câu hỏi](./plans/01d-question-images.md) hoàn tất (2026-12-22): route `/assets/{asset_id}` đọc ảnh đã lưu của gói mà phiên đang mở ghim, qua port `QuestionImageSource`; không cấu hình thì trả 503.

05.01 hoàn tất. Chưa nối Engine, token/role thật hoặc WebSocket; CLI truyền `voice: None` và readiness giữ false.

### 05.02 — Authentication

- [x] Tạo ephemeral local session token.
- [x] Phân role control/overlay.
- [x] CORS deny-by-default.
- [x] Reject Origin không hợp lệ.

[05.02 — Local auth](./plans/02-local-auth.md) hoàn tất (2026-11-21).

- `LocalAuth` sinh token control cho mỗi lần chạy và token overlay theo client ID (tối đa 8, rotate/revoke), từ OS CSPRNG. Registry chỉ giữ SHA-256 digest của token.
- `require(bearer, role)` trả 401/403. `LocalAuth` implement `voice::OverlayAuthenticator`.
- HTTP chỉ nhận `Authorization: Bearer`. WebSocket `?token=` dành cho 05.04.
- Host/Origin/Sec-Fetch-Site guard và việc không trả CORS allow headers giữ nguyên từ 05.01a/b. Command/WebSocket route mới của 05.03/05.04 phải đi qua cùng middleware.
- Thêm 5 test: Local API 37 test, Rust workspace 352 test đạt. Xem [ADR 0022](../../docs/decisions/0022-local-session-auth.md).

### 05.03 — Command API

- [x] Start/stop session.
- [x] Prepare/start/close/skip round.
- [x] Replay/cancel voice.
  - `cancel_voice` đã có từ 10.04b; 03.06 bổ sung durable round command receipt, retry sau restart trả duplicate.
  - `replay_voice` hoàn tất ở 03.07: Engine cấp job ID/deadline mới và durable receipt; cần provider cho command mới, receipt cũ retry được khi không provider.
- [x] Mapping domain error thành stable error code.

[05.03 — Command API](./plans/03-command-api.md) hoàn tất phần không bị chặn (2026-11-21).

- `POST /control/commands`, chỉ role control: nhận GameCommand v1, trả GameCommandResult v1.
- `CommandRuntime` chuyển `SessionEngine` sang một worker thread duy nhất, với bounded queue, timeout 5 giây và poll timer vòng qua `RuntimeClock` inject.
- Cache bounded các kết quả accepted/rejected để trả `duplicate`/`command_id_conflict`. Lỗi store được phân loại qua `StoreFailure` do app truyền vào.
- Thêm 8 test: Local API 45 test, Rust workspace 360 test đạt. Xem [ADR 0023](../../docs/decisions/0023-command-api-worker.md).

### 05.04 — WebSocket sync

- [x] Snapshot handshake.
- [x] Sequence-numbered delta stream.
- [x] Resync khi mất sequence.
- [x] Heartbeat và reconnect policy.
- [x] Bounded outbound queue cho slow client.

[05.04 — WebSocket state sync](./plans/04-websocket-sync.md) hoàn tất (2026-11-21).

- `/ws/overlay` (role overlay) và `/ws/control` (role control) phát GameSnapshot/OverlayDelta v1 từ `StateStream` do Engine worker publish.
- `hello` có cursor được replay từ history 256 delta, ngược lại nhận snapshot. Resync trả snapshot. Effect có ID cố định.
- Ping 15 giây, idle 45 giây; broadcast bounded 256, client lag nhận snapshot.
- Thêm 6 test, trong đó mọi message WebSocket được validate bằng JSON Schema contract. Local API 51 test, Rust workspace 366 test đạt. Xem [ADR 0024](../../docs/decisions/0024-websocket-state-stream.md).

### Event ingress (điều kiện tiên quyết cho Simulator 06)

- [x] Engine worker nhận PlatformEvent JSON qua `EngineHandle`. Mỗi session có một `EventIngestion` cho mỗi nguồn (platform, room), tối đa một phòng cho mỗi nền tảng (03.08); phòng khác trên cùng nền tảng trả `source_conflict`.
- [x] Event được drain ngay (`drain_and_poll`), nên kết quả trả về là kết quả Engine thật: `answer_buffered`, `duplicate_event`, `outside_answer_window`, ...
- [x] `POST /control/events` (role control, ≤ 16 KiB) chỉ bật khi app truyền `RuntimeServices.events`. Connector production chạy in-process, không đi qua HTTP.
- [x] View cũng được publish khi answer đã nhận hoặc số participant đổi.

Test `tests/events.rs` với Engine + SQLite thật kiểm:

- Không có session; countdown; cửa sổ mở qua poll.
- Answer đúng được buffer; gửi lại cùng `event_id` trả duplicate; sai room trả `source_conflict`; JSON sai; token overlay bị 403; comment sau khi close bị reject.
- Sau complete, người trả lời đúng có điểm còn probe sai có 0 điểm.

### 05.05 — Emergency voice mute

- [x] Control-only GET/POST, runtime ID/revision và bounded accepted receipts theo contract 00.06.
- [x] Dừng queue/artifact trước callback Cancelled vào Engine; retry khi store lỗi, chặn synthesis/job mới khi mute và bỏ response/ACK muộn.
- [x] Unmute không tự phát lại; schema-valid WebSocket và Overlay snapshot dừng stale audio sau reconnect/restart.

[Plan 05.05](./plans/05-emergency-voice-mute.md) hoàn tất: 427 Rust workspace test và 131 Overlay test pass, fmt/Clippy/typecheck/lint/build sạch; không dependency/migration mới hoặc thay schema game-state v1.

## Trạng thái module

05.01–05.05 và event ingress đã hoàn tất; replay/cancel voice có durable receipt từ 03.06–03.07, emergency mute qua endpoint control riêng. HTTP manifest/ACK/restart/mute và schema-valid WebSocket đã có test. Composition Studio/recovery UI và nghiệm thu audio browser/OBS thực tế thuộc các gói tiếp theo.

Nghiệm thu:

- LAN client không truy cập được: bind 127.0.0.1 cùng Host/Origin guard.
- Overlay reconnect nhận snapshot hiện tại hoặc replay: có test.
- Slow overlay không chặn Game Engine: worker chỉ publish vào broadcast bounded.
- Provider voice treo không tích lũy backlog vô hạn: channel bounded 8, job stale bị bỏ trước tổng hợp; đầy trả failed về Engine. Có regression và integration 10 session (10.04b, 2026-11-25).

## Nghiệm thu

- LAN client không truy cập được theo cấu hình mặc định.
- Overlay reconnect nhận snapshot hiện tại.
- Slow overlay không chặn Game Engine.

## Tài liệu liên quan

- [Game Engine plan](../game-engine/PLAN.md)
- [Contract rules](../../docs/architecture/CONTRACT_RULES.md)
- [Rust standards](../../docs/standards/RUST.md)
- [Overlay plan](../../apps/overlay/PLAN.md)
