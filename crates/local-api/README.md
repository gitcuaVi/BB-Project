# Local API

05.01a–c và 05.02 cung cấp:

- HTTP bootstrap chỉ trên 127.0.0.1.
- Production overlay assets.
- HTTPS avatar proxy.
- Voice playback routes (manifest/WAV/ACK) qua port.
- Ephemeral local session token theo role control/overlay.

- Command API `POST /control/commands` (05.03).

- WebSocket state sync `/ws/overlay`, `/ws/control` (05.04).

## Event ingress (dev/simulator)

`RuntimeServices.events = Some(EventIngressApi::new(auth, runtime.handle()))` bật `POST /control/events`.

### Request

- Role control; body là một PlatformEvent v1 JSON, tối đa 16 KiB.
- Engine thay `occurred_at`/`local_received_at_monotonic_ms` bằng clock của worker; timestamp từ client không được tin.

### Response

Response chỉ dùng cho dev, không phải contract: `{"status": ..., "code": ...}` với HTTP 200.

| Status | Code |
|---|---|
| `accepted` | `answer_buffered`, `participant`, `gift`, `connector_status` |
| `duplicate` | `duplicate_event`, `duplicate_answer` |
| `rejected` | `outside_answer_window`, `no_active_session`, `source_conflict`, `invalid_event`, ... |
| `backpressure` | — |

Worker bận trả HTTP 503.

### Giới hạn

Mỗi session có một nguồn (platform, room) cho mỗi nền tảng; phòng thứ hai trên cùng nền tảng trả `source_conflict`, còn nền tảng khác là một nguồn khác trong cùng phiên. Connector production (09) sẽ dùng cùng `EngineHandle` in-process.

## WebSocket state sync

Embedding app truyền `RuntimeServices.state = Some(StateSyncApi::new(auth, runtime.state_stream()))`, cùng `CommandRuntime` với Command API.

### Kết nối

- Token qua `?token=` theo role: overlay → `/ws/overlay`, control → `/ws/control`.
- Client gửi `hello` trong 10 giây:
  - Có cursor còn trong history 256 delta → replay đúng phần thiếu.
  - Ngược lại → snapshot.
- `resync_request` → snapshot mới.
- Message sai protocol → đóng 1008.

### Nội dung message

- Delta: `session_updated`, `round_updated`, `leaderboard_updated`, `effect_triggered` (`round_started`/`time_up`/`winner_revealed`), `voice_updated`.
- Round không chứa đáp án trước khi công bố.
- `recent_comments`/`connectors` rỗng và `voice.current_job` là `null` cho tới khi có ingestion/Voice Runtime.

### Heartbeat và backpressure

Ping mỗi 15 giây, idle 45 giây thì đóng. Mỗi client có queue 256 message: client chậm nhận snapshot thay vì backlog, gửi quá 5 giây thì đóng. Xem [05.04](./plans/04-websocket-sync.md), [ADR 0024](../../docs/decisions/0024-websocket-state-stream.md).

## Command API

`POST /control/commands` nhận GameCommand v1 và trả GameCommandResult v1 với HTTP 200, kể cả khi command bị rejected.

HTTP status chỉ dùng cho lỗi transport/auth:

| Status | Trường hợp |
|---|---|
| 503 | Chưa cấu hình, hoặc queue đầy |
| 401 | Token sai |
| 403 | Không phải role control |
| 415 | Không phải JSON |
| 413 | Body > 16 KiB |
| 400 | Không đọc được JSON hoặc `command_id` |

### Nối vào app

Embedding app:

1. Mở Engine (`SessionEngine::open`/`restore`).
2. Gọi `CommandRuntime::spawn(engine, classify, Arc::new(SystemClock::default()), CommandRuntimeConfig::standard()?)`.
3. Truyền `BootstrapConfig.commands = Some(CommandApi::new(auth, runtime.handle()))`.
4. Khi tắt: gọi `runtime.shutdown()` ngoài async executor để lấy lại Engine.

### Worker

- Worker là owner duy nhất của Engine.
- Queue bounded 64; HTTP chờ tối đa 5 giây, quá hạn trả `command_timeout`.
- Poll timer vòng mỗi 50 ms. `EngineHandle::last_runtime_error()` báo lỗi poll/internal gần nhất.

### Idempotency

Cache 4096 kết quả theo `command_id`: cùng nội dung → `duplicate`, khác nội dung → `command_id_conflict`. Lỗi internal, timeout và validation không cache.

`cancel_voice`/`replay_voice` dùng durable Engine round command (03.06–03.07). Replay chỉ từ showing_result khi session active, tạo job ID/deadline mới và giữ result/score; command mới cần provider, thiếu trả `voice_unavailable`. Retry sau restart trả duplicate kể cả không provider, không tự phát audio hoặc dừng job hiện tại. Manifest/ACK dùng job ID mới và round ID gốc. Xem [05.03](./plans/03-command-api.md), [ADR 0028](../../docs/decisions/0028-durable-voice-replay.md).

## Local auth

`LocalAuth::generate()` trả registry và token control của lần chạy. `issue_overlay(client_id)` cấp token cho từng Browser Source:

- Tối đa 8 client.
- Cấp lại cho cùng client sẽ rotate, token cũ hết hiệu lực.
- `revoke_overlay` thu hồi token.

Token gồm 32 byte từ OS CSPRNG, mã hóa base64url 43 ký tự. Registry chỉ giữ SHA-256. `LocalSessionToken` có `Debug` redacted; lấy giá trị qua `expose()`.

`require(bearer, role)` trả 401 khi token không hợp lệ hoặc đã thu hồi, 403 khi sai role. HTTP routes chỉ đọc `Authorization: Bearer`. WebSocket overlay (05.04) sẽ nhận `?token=` vì browser không đặt được header.

Token không có trong discovery file hoặc log, và CLI không tạo token. Xem [05.02](./plans/02-local-auth.md), [ADR 0022](../../docs/decisions/0022-local-session-auth.md).

## Chạy bootstrap

Build overlay theo hướng dẫn của apps/overlay trước, rồi từ repository root:

```sh
cargo run -p live-quiz-local-api --locked -- target/local-api.lock apps/overlay/dist
```

Có thể thêm preferred port làm argument thứ ba. Port đang bị dùng thì chọn ephemeral port; địa chỉ/port/pid được ghi vào metadata file, không có token. Parent directory phải tồn tại và là runtime directory riêng đáng tin cậy. `<lock>.guard` giữ OS lease; `<lock>` đọc được cho discovery cả trên Windows. Không xóa guard file khi process đang chạy. Metadata có thể stale sau crash/trống lúc startup, reader cần retry và probe health.

CLI bắt Ctrl-C để graceful shutdown, clear metadata và thả lease. Kill process cũng thả OS lock; lần bind sau tiếp quản file stale. Chưa có forced shutdown deadline cho connection không hoàn tất.

## Endpoints và readiness

| Route | Hành vi |
|---|---|
| GET /health | 200, JSON status ok |
| GET /ready | 503 mặc định; 200 khi application preflight set_ready(true) |
| GET /overlay | 308 tới /overlay/ |
| GET /overlay/ và assets | Production build với CSP/nosniff/no-store/no-referrer |
| GET /avatar?src=<https-url> | PNG đã kiểm tra/normalize, bounded cache và timeout |
| GET/HEAD /voice/{job_key} | WAV canonical (audio/wav, Content-Length); 503 khi chưa cấu hình VoicePlayback |
| GET/HEAD /voice/{job_key}/manifest | Manifest JSON suy ra từ WAV; 503 khi chưa cấu hình |
| POST /voice/{job_key}/ack | 204 cho mọi ACK hợp lệ; 503 khi chưa cấu hình |

CLI chỉ bootstrap nên giữ readiness false. Embedding app dùng BoundServer::bind, Readiness handle và serve(shutdown_future), không suy ra game ready chỉ từ socket bound. Các handler không gọi Engine hoặc tự quyết định game state.

Host/Origin ngoài local authority và Sec-Fetch-Site cross-site/same-site bị từ chối, không có CORS allow headers; chưa có token/role auth của 05.02. Overlay assets được load bounded trước serve (512 file, 8 MiB/file, 64 MiB tổng), không phục vụ source maps, hidden paths hoặc symlink. Overlay request chỉ lookup map đã nạp, không mở filesystem path do client gửi. CSP giữ đúng apps/overlay/index.html.

## Avatar proxy

Chỉ HTTPS:443, URL tối đa 2048 byte, không credentials/fragment/IP literal/local name. DNS tối đa 32 answers, tất cả phải qua public-address policy; pin địa chỉ đã kiểm tra vào HTTP client, giữ TLS hostname/certificate validation. Không redirect, environment proxy hoặc chuyển Authorization/Cookie/Referer của caller ra CDN.

Fetch/normalize deadline 2 giây, connect 1 giây; tối đa 2 cache misses concurrent, lượt thừa trả 429. Native DNS và codec chạy blocking worker có owned permit, không tạo backlog mới khi caller timeout; native DNS/CPU job đang chạy không bị forcibly cancel.

Body tối đa 512 KiB kể cả chunked. Chỉ MIME/magic PNG/JPEG/WebP khớp và decode được; strict dimensions ≤512×512, decoder allocation budget 16 MiB best effort. Proxy re-encode static RGBA PNG tối đa 1 MiB, bỏ metadata/animation/upstream headers. Không SVG hoặc compressed Content-Encoding. Cache memory TTL 5 phút, tối đa 64 entries/16 MiB, không cache failures hoặc lưu source URL/query vào log/SQLite. Browser response vẫn no-store, cache backend phục vụ lần kế tiếp.

400 input sai, 403 address/fetch-site blocked, 429 busy, 504 timeout, 415 MIME/raster lỗi, 413 vượt size, 502 upstream/DNS/network. Overlay dùng chữ cái fallback khi ảnh lỗi như trước. Xem [05.01b](./plans/01b-avatar-proxy.md), [ADR 0019](../../docs/decisions/0019-bounded-avatar-proxy.md).

## Voice playback

Theo [contract voice playback v1](../../contracts/events/voice-playback.v1.md).

### Job key

`job_key` là canonical unpadded base64url của UTF-8 `voice_job_id`. Server decode, re-encode phải ra đúng key, sau đó validate opaque ID. Key không bao giờ được dùng làm file path. Path chứa `%` trả 400.

### Cấu hình và ports

Embedding app truyền `BootstrapConfig.voice = Some(VoicePlayback::new(auth, artifacts, acks))`. Ba port non-blocking:

- `OverlayAuthenticator` (05.02): bearer → client, hoặc 401/403.
- `VoiceArtifactSource` (10.04).
- `PlaybackAckSink`.

CLI truyền `None`: mọi `/voice/*` trả 503.

### Phục vụ artifact

- Thứ tự kiểm: configured → auth → key → lookup.
- Mapping: 404 unknown, 409 chưa ready, 410 gone, 403 not owner, 503 unavailable hoặc artifact sai job.
- `ReadyVoiceArtifact::from_wav` reject header không canonical, extra chunk, độ dài lẻ hoặc ngoài 46..=1440044 byte.
- Range bị bỏ qua (200 toàn file). Không có Content-Encoding.

### ACK

- Kiểm theo thứ tự: auth → `application/json` (415) → ≤ 4 KiB (413) → schema (400) → job khớp key (400) → client khớp auth (403).
- Dedup `(client_id, event_id)`, tối đa 1024 entry, FIFO: trùng payload trả 204, khác payload trả 409.
- Sink unavailable trả 503 và không ghi dedup.
- Stale/late/terminal do owner quyết định; mọi ACK sink nhận đều trả 204.

Không log token, ID hoặc body. Xem [05.01c](./plans/01c-voice-artifact-serving.md), [ADR 0021](../../docs/decisions/0021-voice-artifact-serving.md).

## Kiểm thử và dependency

05.01c thêm 11 test: 7 unit test (key, WAV, fixture manifest/ACK, dedup) và 4 HTTP test. Local API có 32 test, Rust workspace 347 test đạt. Dependency mới:

- `live-quiz-domain` và `live-quiz-connector-core` cho core ID/timestamp types.
- `sha2` từ workspace.
- `base64` 0.22, đã có trong lock.

05.02 thêm 5 test (4 auth unit test và 1 HTTP test với `LocalAuth` thật): Local API có 37 test, workspace 352 test đạt. Dependency mới: `getrandom` 0.3 (feature `std`), đã có trong lock.

05.03 thêm 8 test (5 unit test wire/fixture/UTC và 3 HTTP test với Engine + SQLite thật): Local API có 45 test, workspace 360 test đạt. Dependency mới: `live-quiz-game-engine`; dev-dependency `live-quiz-persistence-sqlite` và `rusqlite`.

05.04 thêm 6 test (4 unit test stream/effect/client message và 2 WebSocket test, mọi message được validate bằng JSON Schema contract): Local API có 51 test, workspace 366 test đạt. Dependency mới: feature `ws` của Axum; dev-dependency `tokio-tungstenite`, `futures-util` và `jsonschema`.


21 Local API tests gồm 8 bootstrap HTTP/subprocess và 13 avatar policy/codec/cache/fixture HTTP tests. Không gọi CDN thật trong CI. Toàn Rust workspace 336 test đạt; fmt/Clippy all-targets/all-features -D warnings sạch. CI rust hiện có tự chạy crate qua workspace.

Axum 0.8 (lock 0.8.9), Tokio 1 (lock 1.54.1), fs2 0.4 (lock 0.4.3) chỉ nằm ở adapter này. Không đổi dependency của Domain/Engine. [Axum serve/graceful shutdown](https://docs.rs/axum/0.8.9/axum/serve/struct.Serve.html) là API được dùng trong BoundServer. Xem ADR 0018 cho tradeoffs và phần còn lại.

05.01b thêm Reqwest 0.12.28/Rustls cho bounded HTTPS streaming/DNS pinning và image 0.25.9 chỉ PNG/JPEG/WebP cho raster normalization. Axum query extraction và serde phục vụ query validation; các dependency này không đi vào Domain/Engine. Xem [Reqwest ClientBuilder](https://docs.rs/reqwest/0.12.28/reqwest/struct.ClientBuilder.html), [image limits](https://docs.rs/image/0.25.9/image/struct.Limits.html).

## Emergency voice mute

GET `/control/voice-mute` (control bearer) trả runtime_id/revision/is_muted. POST cùng path nhận VoiceMuteCommand v1 với command_id, runtime_id, expected_revision và boolean is_muted; MIME application/json, tối đa 4 KiB. Response no-store, business outcomes accepted/duplicate/rejected theo [contract](../../contracts/events/voice-mute.v1.md).

Mute dừng queue/artifact trước callback Cancelled vào Engine và chặn job mới; lỗi store được ghi và callback retry khi poll. Overlay nhận terminal status v1. Unmute không resume audio, replay cần ID mới. Setting/receipt volatile, restart sinh runtime ID mới; client đọc GET lại và không apply reply revision cũ lên state mới hơn. CLI thiếu CommandApi vẫn trả 503.

## Tài liệu liên quan

- [Module plan](./PLAN.md)
- [05.01a scope](./plans/01a-bootstrap-overlay.md)
- [ADR 0018](../../docs/decisions/0018-loopback-bootstrap.md)
- [Module dependencies](../../docs/architecture/MODULE_DEPENDENCIES.md)
