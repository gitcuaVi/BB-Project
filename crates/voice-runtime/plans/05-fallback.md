# 10.05 — Fallback và circuit breaker

- [ ] Local OS TTS adapter. Chưa làm: Windows SAPI cần gọi API hệ điều hành và không kiểm thử được trong CI Linux. Adapter sẽ implement `SpeechSynthesizer` rồi cắm làm `primary` hoặc lớp fallback thứ hai.
- [x] Pre-recorded generic clips.
- [x] Timeout budget theo job.
- [x] Circuit breaker sau lỗi liên tiếp.
- [x] Health state hiển thị trong Studio (API `health()`; UI thuộc Studio 08).
- [x] Manual retry và emergency mute, ở phía runtime. Emergency mute trên Overlay vẫn chờ contract (07.05).

## Nghiệm thu

- OpenAI outage không làm dừng session.
- Circuit breaker tự phục hồi sau cooldown/test request.

## Kết quả (2026-11-21)

`FallbackSynthesizer` (`src/fallback.rs`) implement `SpeechSynthesizer` và bọc provider chính, ví dụ OpenAI 10.03 khi có. `primary = None` nghĩa là chỉ phát clip.

### Timeout budget

- Provider chính chạy trên thread riêng với deadline mặc định 5 giây.
- Quá hạn hoặc lỗi thì dùng clip, nên vòng không bị chặn. Thread chậm bị bỏ lại; breaker giới hạn số lần điều này xảy ra.
- Audio rỗng hoặc dài hơn 30 giây được tính là `InvalidAudio`.

### Circuit breaker

| Trạng thái | Hành vi |
|---|---|
| Closed | Gọi provider chính. Mặc định 3 lỗi liên tiếp → Open. |
| Open | Bỏ qua provider trong cooldown (mặc định 30 giây theo monotonic clock inject). Hết cooldown → HalfOpen. |
| HalfOpen | Cho đúng một job thử: thành công → Closed, lỗi → Open lại. |

`reset()` là manual retry: đóng breaker để job kế tiếp thử lại provider chính.

### Clip

- `ClipLibrary::from_wavs` nhận WAV canonical (PCM s16le mono 24 kHz) cho hai loại: có người thắng và không ai đúng. File khác định dạng bị từ chối, không resample.
- `ClipLibrary::chimes()` sinh chime sẵn khi không có file. Clip không đọc tên hay đáp án.

### Mute

`set_muted(true)` làm job thất bại ngay. Worker báo `finish_round_voice(Failed)`, nên Engine sang showing_result không chờ timeout. Đây cũng là đường xử lý chung khi tạo audio thất bại.

### Health

`health()` trả breaker state, số lỗi liên tiếp, mã lỗi cuối, cờ mute và tổng số job dùng fallback. Không chứa text, tên hay secret.

### Disclosure

Nhãn AI theo provider chính, kể cả lúc đang dùng clip.

### Thay đổi port

`SpeechSynthesizer::synthesize` nhận `&Announcement` (để clip chọn theo loại). Thêm `SynthesisError::Muted`.

## Validation

- 6 test Voice Runtime:
  - Dùng audio của provider chính; lỗi thì dùng clip đúng loại.
  - Timeout không chờ provider chậm.
  - Breaker mở, half-open, mở lại rồi phục hồi.
  - Mute, reset và chế độ chỉ clip.
  - Clip từ WAV golden.
  - Decode WAV round-trip và từ chối file không canonical.
- 1 test end-to-end: provider bị mute → job failed → complete session được chấp nhận mà không tiến clock, artifact 410.

Voice Runtime có 19 test; workspace 400 test đạt.

## Tài liệu liên quan

- [Voice Runtime plan](../PLAN.md)
- [OpenAI Realtime adapter](./03-openai-realtime.md)
- [Troubleshooting map](../../../docs/operations/TROUBLESHOOTING_MAP.md)
