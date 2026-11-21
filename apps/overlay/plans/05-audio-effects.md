# 07.05 — Audio và effects

- [!] Audio queue nhận artifact/job từ Voice Runtime. **Còn chờ consumer:** [contract v1 đã có ở 00.05](../../../contracts/events/voice-playback.v1.md), Local API 05.01c đã có route manifest/WAV/ACK (fail closed 503) và 05.02 đã có token/role overlay, nhưng Voice producer 10.04 chưa triển khai. Phần quyết định phát theo `voice_job_id` đã xong; authenticated fetch/Blob lifecycle/CSP và ACK integration chưa làm.
- [x] Unlock audio theo OBS Browser Source behavior.
- [x] Không phát trùng voice_job_id.
- [x] Effect đúng/sai/winner/gift có cooldown.
- [!] Emergency mute. Logic dừng/xoá hàng đợi đã xong. **Bị chặn:** chưa có field/command nào trong contract để Studio bật mute tới Overlay.

## Nghiệm thu

- Audio job phát đúng thứ tự.
- Reconnect không tự phát lại job đã completed.

## Kết quả

- **`effects/effectScheduler.ts`** (pure):
    - Effect đã dedup theo `effect_id` ở reducer; ở đây thêm cooldown theo loại: correct_answer 400 ms, gift 1,5 giây. round_started, time_up, winner_revealed không bao giờ bị chặn.
    - Tối đa 4 effect cùng lúc (bỏ cái cũ nhất), mỗi effect tự hết hạn theo thời lượng. Có đếm số effect bị bỏ để làm metric.
    - `EffectLayer` hiển thị phía trên layout.
- **`audio/voicePlayback.ts`** (pure):
    - Mỗi `voice_job_id` phát tối đa một lần.
    - Chỉ bắt đầu khi thấy job chuyển sang `playing` qua delta trực tiếp. Job đang/đã chạy lúc Overlay mới kết nối (snapshot) thì không phát, nên reconnect hay refresh không phát lại hoặc phát nửa chừng.
    - Job mới xếp hàng FIFO, không phát chồng.
    - `completed`/`failed`/`cancelled`/`timed_out` dừng job hoặc bỏ khỏi hàng đợi.
    - `setMuted(true)` dừng job đang phát, xoá hàng đợi và bỏ qua job mới.
- **`audio/audioOutput.ts`:**
    - Phát qua `HTMLAudioElement` từ `../voice/<voice_job_id>`. Đây là quy ước tạm, chờ contract 10.04; route đã ghi vào plan Local API.
    - Nếu autoplay bị chặn (trình duyệt thường), output thử lại ở tương tác đầu tiên. OBS Browser Source cho phép autoplay.
    - Lỗi phát được coi là job kết thúc để hàng đợi chạy tiếp; Engine có timeout.
- **Nghiệm thu:** "phát đúng thứ tự" và "reconnect không phát lại completed" có test ở mức quyết định. Phát audio thật cần Voice Runtime và Local API.

## Tài liệu liên quan

- [Overlay plan](../PLAN.md)
- [Voice Runtime plan](../../../crates/voice-runtime/PLAN.md)
- [OBS Integration plan](../../../crates/obs-integration/PLAN.md)
