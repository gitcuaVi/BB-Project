# 07.05 — Audio và effects

- [x] Audio queue nhận artifact/job từ Voice Runtime. Phía Overlay đã xong theo [contract v1](../../../contracts/events/voice-playback.v1.md) (2026-11-21):
    - Authenticated fetch manifest/WAV và kiểm WAV.
    - Phát qua Blob URL, CSP `media-src 'self' blob:`.
    - ACK started/completed/failed.
    
    Voice producer 10.04b đã có. 15.02a xác nhận bundle production phát clip fallback và gửi ACK từ Chromium qua Local API thật, gồm job gốc và replay. CLI bootstrap mặc định chưa cắm provider.
- [x] Unlock audio theo OBS Browser Source behavior.
- [x] Không phát trùng voice_job_id.
- [x] Replay 03.07: job ID mới trong cùng round phát một lần qua playing delta; status cũ không dừng replay, snapshot không tự phát; showing_result → announcing giữ result và không mở timer. 128 Overlay test pass, typecheck/lint/build sạch (2026-11-25).
- [x] Effect đúng/sai/winner/gift có cooldown.
- [x] Emergency mute (00.06/05.05): control endpoint dừng queue/provider output và phát terminal voice status v1. Overlay dừng audio/fetch theo status; snapshot sau bỏ lỡ delta hoặc runtime restart còn dừng current audio/xóa queue kể cả job khác ID/null. Unmute cần job/replay mới. Không đổi schema game-view của consumer cũ.
- [x] Trang kiểm hình 9:16 và âm thử xuất trong bundle production. [Studio 08.02s](../../studio/plans/02s-obs-overlay-audio-test.md)

## Nghiệm thu

05.05 đã khép emergency mute qua server thật và schema-valid WebSocket. 131 Overlay tests pass, typecheck/lint/build sạch. 15.02a đã đạt audio E2E trên Chromium. 15.02b đã kiểm tín hiệu clip offline trên mixer OBS Browser Source và ACK cho clip đầu lẫn replay. Endurance bốn giờ còn mở.

- Audio job phát đúng thứ tự.
- Reconnect không tự phát lại job đã completed.

## Kết quả

- **`effects/effectScheduler.ts`** (pure):
    - Effect đã dedup theo `effect_id` ở reducer; ở đây thêm cooldown theo loại: correct_answer 400 ms, gift 1,5 giây. round_started, time_up, winner_revealed không bao giờ bị chặn.
    - Tối đa 4 effect cùng lúc (bỏ cái cũ nhất), mỗi effect tự hết hạn theo thời lượng. Có đếm số effect bị bỏ để làm metric.
    - `EffectLayer` hiển thị phía trên layout, mỗi effect một dòng ở góc dưới bên phải vùng an toàn, mới nhất nằm dưới cùng (2026-12-22; trước đó ở giữa màn hình và che đáp án). Effect mới nhất không che câu hỏi, kết quả, hàng xếp hạng hay nhãn giọng AI; test đo trong Chromium headless. Khi có từ hai effect cùng lúc, effect cũ hơn có thể che bảng xếp hạng trong chốc lát.
- **`audio/voicePlayback.ts`** (pure):
    - Mỗi `voice_job_id` phát tối đa một lần.
    - Chỉ bắt đầu khi thấy job chuyển sang `playing` qua delta trực tiếp. Job đang/đã chạy lúc Overlay mới kết nối (snapshot) thì không phát, nên reconnect hay refresh không phát lại hoặc phát nửa chừng.
    - Job mới xếp hàng FIFO, không phát chồng.
    - `completed`/`failed`/`cancelled`/`timed_out` dừng job hoặc bỏ khỏi hàng đợi.
    - `setMuted(true)` dừng job đang phát, xoá hàng đợi và bỏ qua job mới.
- **`audio/voiceArtifact.ts`:**
    - `job_key` là base64url không padding của UTF-8 `voice_job_id`, giống `VoiceJobId::job_key` của Local API.
    - Tải `../voice/{job_key}/manifest` và `../voice/{job_key}` bằng `fetch` với header `Authorization: Bearer` (token không nằm trong URL), `cache: no-store`, `credentials: omit`.
    - Manifest phải qua validator sinh từ schema và khớp `voice_job_id`. WAV được kiểm canonical header, `byte_length`, `sample_count`, `duration_ms` và SHA-256.
    - Lỗi mạng/HTTP → `media_error`; sai dữ liệu → `decode_error`.
- **`audio/playbackAck.ts`:**
    - ACK qua validator. `playback_started` luôn có elapsed 0; elapsed bị chặn ở 30 giây.
    - Mỗi (job, event_type) có một `event_id` (UUID) cố định, nên retry gửi đúng payload cũ.
    - Lỗi mạng/5xx retry 2 lần; 4xx không retry. ACK lỗi không throw, vì Engine có timeout.
- **`audio/audioOutput.ts`:**
    - Artifact hợp lệ được phát qua Blob/object URL; URL bị revoke khi job kết thúc, dừng hoặc unmount.
    - ACK `playback_started` ở event `playing` đầu tiên, `playback_completed` khi `ended`, `playback_failed` với `decode_error`/`media_error` khi tải/kiểm/phát lỗi.
    - Autoplay bị chặn: báo `autoplay_blocked` một lần (Engine kết thúc job), vẫn thử phát lại ở tương tác đầu tiên cho preview trình duyệt mà không ACK thêm. OBS Browser Source cho phép autoplay.
    - `stop` do Engine (job kết thúc) hoặc mute chỉ dừng và revoke, không ACK.
- **URL Browser Source:** Studio cấp `?token=<overlay token>&client=<client_id>`. `client_id` phải khớp client đã cấp token. Thiếu `client` thì vẫn phát nhưng không ACK.
- **Nghiệm thu:** "phát đúng thứ tự" và "reconnect không phát lại completed" có test ở mức quyết định. Fetch/kiểm WAV golden/ACK/vòng đời Blob có 9 test. Audio clip offline đã chạy xuyên suốt trên Chromium và OBS Browser Source tại 15.02a–b. Kiểm phát âm tiếng Việt qua Windows TTS trong OBS còn mở.

## Tài liệu liên quan

- [15.02a — Overlay và voice qua trình duyệt](../../../tests/plans/02-browser-voice.md)
- [15.02b — Nghiệm thu audio qua OBS Browser Source](../../../tests/plans/03-obs-browser-source.md)

- [Overlay plan](../PLAN.md)
- [Voice Runtime plan](../../../crates/voice-runtime/PLAN.md)
- [OBS Integration plan](../../../crates/obs-integration/PLAN.md)
