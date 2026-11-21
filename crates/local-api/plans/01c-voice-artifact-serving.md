# 05.01c — Voice artifact serving và playback ACK port

## Phạm vi

Triển khai phía Local API của [voice playback v1](../../../contracts/events/voice-playback.v1.md) và [OpenAPI local voice](../../../contracts/openapi/local-voice.v1.openapi.json). Phạm vi gồm GET/HEAD manifest, GET/HEAD WAV và POST ACK. Gói này không gồm:

- Token/role thật (05.02).
- Voice queue, producer và TTL (10.04).
- Overlay fetch/Blob/CSP (07.05).
- Nối Engine.

## Công việc

- [x] Canonical job key: unpadded base64url của UTF-8 `voice_job_id`. Decode rồi re-encode phải ra đúng key, sau đó validate opaque ID. Path có `%` bị coi là non-canonical.
- [x] `ReadyVoiceArtifact::from_wav` kiểm canonical 44-byte header, độ dài và số sample. Manifest JSON (≤ 4 KiB) được suy ra từ chính bytes, gồm cả SHA-256.
- [x] Port `OverlayAuthenticator`, `VoiceArtifactSource`, `PlaybackAckSink`. Không cấu hình `VoicePlayback` thì mọi `/voice/*` trả 503 (fail closed).
- [x] Status mapping:

  | Status | Trường hợp |
  |---|---|
  | 401/403 | Auth |
  | 400 | Key sai |
  | 404 | Unknown |
  | 409 | Chưa ready |
  | 410 | Gone |
  | 403 | Not owner |
  | 503 | Producer unavailable hoặc artifact sai job |

- [x] ACK boundary:
  - Bắt buộc `application/json` (415), body tối đa 4 KiB kể cả chunked (413).
  - Parse đúng schema, kể cả ràng buộc if/then (400).
  - `voice_job_id` trong body phải khớp key (400); `client_id` phải khớp client đã authenticate (403).
  - Dedup bounded theo `(client_id, event_id)`: trùng payload trả 204, khác payload trả 409.
  - Sink unavailable trả 503 và không ghi dedup, để client retry được.
- [x] Unit tests cho key, WAV, fixture và dedup. HTTP integration tests với port giả.

## Hành vi

### Thứ tự kiểm

1. Configured.
2. Auth.
3. Job key.
4. Riêng ACK: MIME → kích thước → schema → so khớp job/client → dedup → sink.

Global middleware 05.01a/b vẫn áp Host/Origin/Sec-Fetch-Site guard và các header CSP/nosniff/no-store/no-referrer.

### Phục vụ artifact

- Range bị bỏ qua, luôn trả 200 toàn bộ WAV. Không có Content-Encoding.
- Content-Length được đặt tường minh để HEAD báo đúng kích thước.
- Producer trả artifact của job khác thì trả 503, không phục vụ bytes sai.

### ACK và dedup

- Local API không quyết định stale/late/terminal. Mọi ACK hợp lệ được chuyển cho owner, và mọi trường hợp sink nhận đều trả 204 để không lộ state.
- Dedup giữ tối đa 1024 entry, evict FIFO. Sau khi bị evict, một retry rất muộn có thể được chuyển lại cho owner. Owner phải idempotent theo contract: terminal job không nhận transition nữa.
- Mutex dedup đồng bộ, không giữ qua `.await`. Port phải non-blocking, ví dụ dùng `try_send` vào bounded channel.

### Auth và an toàn dữ liệu

- Bearer chỉ đọc từ header `Authorization`, không nhận từ query.
- Không log token, ID hoặc body.

### Readiness và CLI

CLI vẫn truyền `voice: None`, readiness vẫn false. Chỉ được nối producer thật khi 05.02 đã cung cấp authenticator thật.

## Validation

11 test mới:

- 7 unit test:
  - ID chứa dot/slash/percent/Unicode và ID dài nhất (1366 ký tự key).
  - Key có padding, trailing bits sai, alphabet hoặc UTF-8 sai, quá dài.
  - Golden WAV sinh manifest đúng bằng fixture `short` và `opaque-unicode-id`.
  - Header sai, có extra chunk, độ dài lẻ, quá ngắn hoặc quá dài.
  - Toàn bộ fixture ACK valid/invalid.
  - `failure_code: null`, key trùng, elapsed ngoài khoảng.
  - Dedup và eviction.
- 4 HTTP test:
  - Fail closed khi không cấu hình.
  - Header WAV/manifest/HEAD và Range bị bỏ qua.
  - Toàn bộ status mapping.
  - ACK: 503 rồi retry, duplicate, 409/415/413/400/403/401, failure trước started.

Kết quả: Local API 32 test, Rust workspace 347 test đạt; fmt/Clippy `-D warnings` sạch; Rust contract validator đạt 340 fixture.

### Dependency

- Thêm `live-quiz-domain` (SessionId/RoundId/EventId) và `live-quiz-connector-core` (UtcTimestamp). Đây là core types, đúng dependency direction.
- `sha2` dùng từ workspace.
- `base64` 0.22 (đã có trong lock qua dependency khác) cho canonical job key.

Xem [ADR 0021](../../../docs/decisions/0021-voice-artifact-serving.md).

## Tài liệu liên quan

- [Local API plan](../PLAN.md)
- [Avatar proxy 05.01b](./01b-avatar-proxy.md)
- [Voice playback contract 00.05](../../../contracts/plans/05-voice-playback.md)
- [Voice audio queue 10.04](../../voice-runtime/plans/04-audio-queue.md)
- [Overlay audio plan](../../../apps/overlay/plans/05-audio-effects.md)
