# 0020 — Bounded WAV artifact và playback ACK contract v1

## Context

Local API 05.01c và Overlay 07.05 bị chặn vì thiếu audio/ACK contract; Voice Runtime 10.04 chưa triển khai. Tách contract prerequisite vào 00.05 trước consumer để tránh invent transport khác nhau hoặc làm cả Voice/OpenAI runtime ngoài thứ tự.

## Decision

- Thêm voice-audio-manifest và voice-playback-ack schema_version 1, fixtures, OpenAPI local-voice và generated SDK validators/types cùng commit. Chỉ thêm schema mới vào release list, không sửa schema v1 đã phát hành hoặc enum VoiceJob hiện tại.
- V1 dùng complete immutable WAV artifact: canonical 44-byte RIFF/fmt/data header, PCM signed little-endian 16-bit mono 24000 Hz. Tối đa 720000 samples/30000 ms/1440044 byte, duration ceil(samples/24), SHA-256 toàn WAV. JSON Schema kiểm shape/bounds; consumer kiểm header/byte/sample/duration/hash arithmetic. Golden fixture là 10 ms PCM silence, không chat/tên/token.
- GET/HEAD manifest và audio dùng derived path với canonical unpadded base64url(UTF-8 voice_job_id) key, tránh URL normalize dot IDs. Không arbitrary URL/path, base64 JSON, multipart, extra RIFF chunks, compression hoặc provider frame trong v1. Content-Length bắt buộc cho WAV, Range có thể bị bỏ qua trả 200 full file. Artifact phải ready trước publish playing delta; metadata không phải autoplay command.
- ACK qua authenticated POST body tối đa 4 KiB: started/completed/failed, event_id, current session/round/job/client, UTC/elapsed chỉ audit. Client identity phải được auth/playback owner kiểm trước, không tin body như authorization. Dedup(client_id,event_id)/payload conflict, stale/terminal/reordered completion hoặc late ACK không transition; failure có thể trước started. Tại deadline owner xử lý transition nào trước thì thắng, không hồi sinh timed_out.
- Engine giữ monotonic deadline, result/score độc lập ACK/AI. Snapshot/reconnect không phát job cũ; replay cần ID mới, không thay bytes của existing artifact. Không định nghĩa emergency mute wire command ở work package này.
- Local bearer/overlay role không nằm trong query/manifest/log. Browser consumer tương lai dùng authenticated fetch → Blob/object URL và revoke đúng lifecycle, cập nhật media-src cho blob local ở 07.05; không sửa CSP/AudioOutput hiện hành trong contract-only commit.
- Tham số queue/store/TTL/concurrency, auth implementation và producer adapter là phạm vi consumer. Route hiện vẫn 503; contract ready không đồng nghĩa voice runtime/playback end-to-end đã hoàn tất.

## Alternatives

- Lấy framing trực tiếp từ provider/OpenAI: ràng consumer với SDK/network và đòi voice integration trước contract.
- Live JSON chunks ngay v1: thêm ordering/backpressure/decoder state trước khi có consumer, vượt dependency hiện tại.
- HTMLAudioElement kèm bearer query: đưa secret vào URL/log/referrer, không chấp nhận.
- Dùng ACK timestamp để extend timer hoặc sửa result: sai ownership và replay invariants.

## Consequences

00.05 mở dependency contract cho 05.01c/10.04/07.05 nhưng không implement các consumer đó. Generated types giữ chính sách generator hiện có: một số conditional required/forbidden chỉ được đảm bảo bởi runtime validator. Các runtime phải thêm binary/conformance checks từ golden; không coi JSON Schema valid là audio bytes hợp lệ.

## Status

Accepted (2026-11-20, work package 00.05).

## Tài liệu liên quan

- [Normative voice playback v1](../../contracts/events/voice-playback.v1.md)
- [00.05 plan](../../contracts/plans/05-voice-playback.md)
- [Local API plan](../../crates/local-api/PLAN.md)
- [Microsoft PCM packing](https://learn.microsoft.com/en-us/windows/win32/multimedia/devices-and-data-types)
- [Microsoft RIFF](https://learn.microsoft.com/en-us/windows/win32/xaudio2/resource-interchange-file-format--riff-)
