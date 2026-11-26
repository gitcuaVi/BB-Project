# 0029 — Runtime voice mute qua control endpoint độc lập

## Context

Overlay có logic dừng audio nhưng chưa có đường điều khiển emergency mute. Game-state v1 là schema strict đang được consumer dùng; thêm một mute command/state vào channel đó sẽ làm consumer cũ không đọc được khi chưa nâng cấp. Mute cần có hiệu lực dù provider hoặc persistence lỗi.

## Decision

- Contract riêng VoiceMuteCommand/State/Result v1 và GET/POST `/control/voice-mute`, chỉ bearer control, giữ nguyên game-command/game-state v1. Schema, fixture, generated SDK, OpenAPI và validator tests phát hành cùng commit 00.06.
- Engine worker sở hữu setting volatile cho toàn runtime. Mọi GET/set qua cùng bounded request queue; HTTP không tự mutate queue hoặc Engine. Setting không phải game state, không chấm điểm và không tự chuyển trạng thái vòng.
- Set là absolute boolean, có runtime ID và expected revision. Mỗi accepted tăng revision; cache 256 accepted receipt để retry, fingerprint gồm toàn command. Runtime mismatch, conflict, revision mismatch/exhaustion trả stable error cùng current state. Duplicate trả original receipt; UI không được ghi đè state mới bằng reply revision cũ.
- Sau eviction, expected revision chặn lệnh cũ áp lại. Restart đổi runtime ID, revision 0/is_muted false; không nhận lệnh từ runtime trước. Không lưu setting/receipt vào SQLite; desktop settings bền vững nằm ngoài phạm vi.
- Khi mute, worker cancel mọi job đang mở trước khi gọi Engine finish callback Cancelled; job mới không đi vào generation/playback. Queue bỏ artifact và kết quả provider/ACK muộn bị bỏ qua. Callback thất bại vì store thì ghi lỗi và thử lại ở poll; mute vẫn có hiệu lực.
- Overlay nhận terminal job state qua WebSocket hiện có để dừng fetch/playback và bỏ job khỏi queue; reconnect không phát lại. Unmute không hồi sinh job cũ, replay mới chỉ hợp lệ khi bỏ mute. Provider đang chạy được phép kết thúc trong budget riêng nhưng audio bị loại.

## Alternatives

- Thêm field/command vào v1 game stream: cần consumer negotiation hoặc migration để consumer strict cũ hoạt động. Endpoint độc lập tránh đổi protocol phát state.
- HTTP ghi thẳng vào queue: tạo nhiều owner, race với state Engine. Không chọn.
- Chỉ gọi mute trên provider: không dừng audio đã có ở Overlay. Không chọn.

## Consequences

- API xác nhận mute setting, không cam kết Engine đã persist cancellation khi store lỗi; terminal queue state vẫn được publish và callback được thử lại. Không dùng game command receipt cho setting runtime.
- Setting mặc định reset sau restart. Studio phải GET state mới; recovery không tự phát audio cũ. Nếu cần giữ mute qua restart, phải bổ sung persistent settings riêng.
- Mute dùng bounded worker queue nên có cùng backpressure/deadline như command; không ngắt SQLite transaction đang chạy hoặc dùng thread thứ hai chuyển game state.
- Chỉ điều khiển voice output hiện có; visual effects không bị xóa. Nghiệm thu âm thanh trong browser/OBS vẫn riêng.

## Status

Accepted (work packages 00.06/05.05/07.05).

## Tài liệu liên quan

- [Mute contract](../../contracts/events/voice-mute.v1.md)
- [Mute plan](../../contracts/plans/06-emergency-voice-mute.md)
- [Voice queue](../../crates/voice-runtime/plans/04-audio-queue.md)
- [Overlay audio](../../apps/overlay/plans/05-audio-effects.md)
