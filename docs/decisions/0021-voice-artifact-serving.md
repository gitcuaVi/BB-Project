# 0021 — Voice artifact serving qua port, fail closed

## Context

Contract voice playback v1 (00.05, [ADR 0020](./0020-voice-playback-contract.md)) đã sẵn sàng. Local API 05.01c cần phục vụ artifact và nhận ACK, nhưng hai phần nó phụ thuộc vẫn chưa có:

- Token/role auth (05.02).
- Voice producer, queue và TTL (10.04).

Contract cấm nối media với producer thật khi chưa có local auth.

## Decision

### Ports và fail closed

Local API định nghĩa ba port non-blocking:

- `OverlayAuthenticator`: bearer → overlay client hoặc 401/403.
- `VoiceArtifactSource`: lookup trả Ready/Unknown/NotReady/Gone/NotOwner/Unavailable.
- `PlaybackAckSink`.

`VoicePlayback` chỉ tạo được khi có đủ cả ba port. `BootstrapConfig.voice = None` giữ mọi `/voice/*` ở 503. Hệ thống không thể ở trạng thái có route mà thiếu auth.

### Artifact

`ReadyVoiceArtifact::from_wav` là cách duy nhất để tạo artifact. Hàm này kiểm canonical header/length và suy ra sample_count, duration_ms, byte_length, SHA-256. Manifest JSON được serialize một lần, nên producer không thể publish manifest lệch bytes.

### ACK

- Local API kiểm boundary: MIME, 4 KiB, schema (gồm ràng buộc if/then), job khớp key, client khớp connection đã authenticate.
- Dedup bounded `(client_id, event_id)`, chỉ ghi sau khi sink nhận.
- Quyết định stale/late/terminal thuộc owner, không thuộc HTTP adapter.

### Job key

Job key dùng crate `base64` (URL_SAFE_NO_PAD, kiểm trailing bits) cộng với bước re-encode so sánh. Không tự viết codec.

## Alternatives

- **Bearer token tạm hard-code hoặc cấu hình từ CLI**: tạo đường auth thứ hai trước 05.02 và có nguy cơ rò token. Không chọn.
- **Local API tự giữ store/TTL artifact**: trùng ownership với Voice Runtime 10.04 (bounded queue/artifact). Không chọn.
- **Dedup ở owner thay vì adapter**: owner vẫn phải idempotent, nhưng contract yêu cầu 409 cho cùng ID khác payload ở HTTP boundary. Dedup tại adapter cho phép trả 409 mà không lộ state.
- **Async port trait**: chưa cần với bounded channel/memory store, và tránh boxed future cho mỗi request. Có thể đổi nếu producer cần I/O.

## Consequences

- Route đã triển khai và được test với port giả. Production vẫn 503 cho tới khi 05.02 và 10.04 implement port.
- Overlay 07.05 có endpoint ổn định để dùng.
- Dedup FIFO 1024 entry: retry quá muộn sau khi bị evict có thể đến owner lần hai. Owner phải bỏ qua transition lặp.
- Local API thêm dependency vào `live-quiz-domain`/`live-quiz-connector-core` (core types), `sha2` và `base64` (adapter). Không có dependency mới nào vào Domain/Engine.

## Status

Accepted (2026-11-21, work package 05.01c).

## Tài liệu liên quan

- [05.01c plan](../../crates/local-api/plans/01c-voice-artifact-serving.md)
- [Normative voice playback v1](../../contracts/events/voice-playback.v1.md)
- [ADR 0020](./0020-voice-playback-contract.md)
- [Module dependencies](../architecture/MODULE_DEPENDENCIES.md)
