# Voice playback v1 — HTTP WAV artifact và acknowledgement

## Ownership và version

Manifest và ACK là hai JSON messages có schema_version 1, khác GameSnapshot/OverlayDelta/VoiceJob hiện hành. Không đổi enum VoiceJob v1 hoặc thêm ready state vào schema đã phát hành: artifact phải ready trước khi owner publish playing delta. Voice Runtime quản lý bounded queue/artifact; Engine quyết định state/timeout/result; Overlay chỉ phát audio và báo observation.

## Binary format và framing

Artifact là một complete immutable WAV, PCM signed little-endian 16-bit, mono, 24000 Hz, canonical RIFF header đúng 44 byte: RIFF(size=byte_length-8), WAVE, fmt (chunk length16, PCM format1, channels1, sample rate24000, byte rate48000, block align2, bits16), data(length=2*sample_count), rồi đúng số PCM bytes. Không metadata/list/extra chunk, compressed codec, multipart, JSON/base64 chunks hoặc provider-specific framing. HTTP là transport của một WAV frame; v1 đợi artifact hoàn tất trước publish, streaming realtime chunks để major version sau.

PCM packing và RIFF nền theo [Microsoft PCM data packing](https://learn.microsoft.com/en-us/windows/win32/multimedia/devices-and-data-types), [Microsoft RIFF](https://learn.microsoft.com/en-us/windows/win32/xaudio2/resource-interchange-file-format--riff-). Canonical header/subset và các giới hạn trên là policy riêng của contract v1, không khẳng định mọi WAV hợp lệ đều có cùng layout.

sample_count 1–720000; duration_ms = ceil(sample_count/24), 1–30000; byte_length = 44 + 2*sample_count, tối đa 1440044 byte. audio_sha256 là lowercase SHA-256 của toàn bộ WAV. Runtime consumer phải kiểm các cross-field/header/body/hash invariants này; JSON Schema chỉ kiểm shape và bounds, không thực hiện phép tính giữa fields. Golden `fixtures/scenarios/voice-playback/short.wav` và manifest valid/short cho consumer tests, là PCM silence 10 ms không chứa tên/chat/secret.

## HTTP transport cho Local API consumer

Derived paths dùng job_key = canonical unpadded base64url(UTF-8 voice_job_id), 2–1366 ASCII characters, alphabet A–Z/a–z/0–9/_/-. GET/HEAD /voice/{job_key}/manifest cho JSON và GET/HEAD /voice/{job_key} cho audio/wav. Server decode UTF-8 hợp lệ, re-encode phải đúng key gốc rồi validate opaque ID; không suy ra filename. Cách này giữ ID như `..`, `/`, `%` hoặc Unicode mà không bị URL dot-segment normalization; percent-encoding ID trực tiếp không đủ cho `.`/`..`.

Không manifest URL tùy ý, upstream URL hoặc file path từ caller. Chỉ ready artifact được serve; manifest tối đa 4 KiB, WAV theo byte_length, Content-Length bắt buộc, no-store/nosniff. V1 không Content-Encoding hoặc Range support: server có thể bỏ Range và trả 200 toàn file; không chunked transfer/multipart.

Unknown job404, known chưa ready409, hết hạn/evicted/terminal410 khi còn tombstone, producer chưa khởi tạo503; malformed request400, thiếu/sai local auth401/403. Bounded store/eviction/TTL cụ thể thuộc consumer implementation, không tự tải lại từ Internet. GET idempotent theo immutable job ID nhưng không phải exactly-once playback token; retry media fetch để load cùng audio không tạo job/transition mới.

Local auth/role tại 05.02 bắt buộc trước khi nối media với producer thật. Endpoints trong work package contract này chưa được mở;05.01b vẫn 503. Không bearer token trong query/manifest/discovery file/log, không đổi CSP để cho remote media. Overlay đang dùng HTMLAudioElement path tạm sẽ chuyển sang contract này ở 07.05 consumer.

## Playback acknowledgement

POST /voice/{job_key}/ack dùng voice-playback-ack JSON ≤4 KiB. Actor là overlay role đã authenticate; client_id phải khớp authenticated connection, nếu không trả 403. voice_job_id trong body phải khớp ID decode từ job_key, nếu không trả 400. Sau boundary/auth checks, context khác current playback owner/session/round/job là stale và bị ignore; không tin client_id khai trong body như authorization. ACK event_id giữ nguyên cùng payload khi retry; dedup theo (client_id,event_id), ID cùng payload khác là conflict. Response 204 cho accepted/duplicate/stale/late ACK để không tiết lộ state; malformed 400, auth 401/403, conflicting identity 409, body quá 4 KiB 413, MIME khác application/json 415. Retry không làm transition lần hai.

started chỉ hợp lệ với job đang playing và elapsed_ms 0, ghi nhận observation không mở timer mới. completed chỉ kết thúc current owned playing job sau started; failed có failure_code cố định và có thể kết thúc trước started (ví dụ autoplay/decode lỗi). Terminal job không nhận transition nữa; duplicate/reordered completed, stale session/round/job/client hoặc ACK sau Engine timeout bị ignore. Không sửa RoundResult/leaderboard, không xác định người thắng, không extend Engine deadline từ occurred_at/elapsed_ms.

Owner có local monotonic deadline/cancellation authoritative. ACK sau deadline bị ignore; tại đúng deadline transition được owner xử lý trước thắng, ACK không hồi sinh job đã timed_out. Snapshot/reconnect không tự phát playing/completed job cũ; chỉ live delta job mới được phép phát. Replay có job ID mới liên kết job cũ ở application/Voice consumer, không reuse artifact ID với bytes khác. Emergency mute wire command chưa được định nghĩa trong v1 này.

Browser audio consumer phải tải bằng authenticated fetch rồi dùng Blob/object URL, không đưa bearer vào query để HTMLAudioElement tải trực tiếp. Consumer 07.05 sẽ thêm CSP media-src cho blob local và revoke object URL khi stop/end/unmount; contract-only work package không sửa CSP hoặc AudioOutput hiện hành.

## Tài liệu liên quan

- [Manifest schema](../json-schema/voice-audio-manifest.v1.schema.json)
- [ACK schema](../json-schema/voice-playback-ack.v1.schema.json)
- [00.05 plan](../plans/05-voice-playback.md)
- [Voice 10.04](../../crates/voice-runtime/plans/04-audio-queue.md)
