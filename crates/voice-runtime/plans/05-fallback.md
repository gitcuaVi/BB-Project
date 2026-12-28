# 10.05 — Fallback và circuit breaker

- [x] Local OS TTS adapter (`WindowsTts`, 2026-11-25). Windows System.Speech qua child process hidden có deadline, implement `SpeechSynthesizer`; CI có job Windows riêng. Composition và settings trong desktop thuộc Studio 08.
- [x] Pre-recorded generic clips.
- [x] Timeout budget theo job.
- [x] Circuit breaker sau lỗi liên tiếp.
- [x] Health state hiển thị trong Studio (API `health()`; UI thuộc Studio 08).
- [x] Manual retry và provider mute trong `FallbackSynthesizer`; emergency mute toàn runtime/Overlay đã có qua control endpoint 05.05. UI đọc trạng thái mute runtime từ GET `/control/voice-mute`, tách khỏi health của provider.

## Nghiệm thu

- OpenAI outage không làm dừng session.
- Circuit breaker tự phục hồi sau cooldown/test request.

## Kết quả (2026-11-21)

`FallbackSynthesizer` (`src/fallback.rs`) implement `SpeechSynthesizer` và bọc provider chính, ví dụ OpenAI 10.03 khi có. `primary = None` nghĩa là chỉ phát clip.

### Timeout budget

- Provider chính chạy trên thread riêng với deadline mặc định 5 giây.
- Quá hạn hoặc lỗi thì dùng clip, nên vòng không bị chặn. Tối đa một call provider chính còn sống; call timeout giữ concurrency slot đến khi thật sự kết thúc. Manual reset hoặc hết cooldown không tạo thêm thread khi provider cũ vẫn treo.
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

Voice Runtime có 19 test; workspace 400 test đạt tại mốc 2026-11-21.

## Bổ sung Windows TTS (2026-11-25)

`WindowsTts::new(timeout, voice_name)` cung cấp giọng đọc offline. `voice_name = None` yêu cầu installed voice `vi-VN`; có thể truyền tên giọng đã cài cho preview. Nếu thiếu voice, không phải Windows hoặc System.Speech lỗi thì trả `Unavailable`, để `FallbackSynthesizer` dùng clip.

Ví dụ composition phía trusted runtime:

```rust,ignore
let os_voice = Arc::new(WindowsTts::new(Duration::from_secs(4), None)?);
let voice = Arc::new(FallbackSynthesizer::new(
    Some(os_voice),
    ClipLibrary::chimes(),
    BreakerPolicy::default(), // outer budget 5 giây > OS budget 4 giây
    monotonic_now_ms,
));
// CommandRuntime::spawn_with_voice(..., voice)
```

- Script tĩnh nhúng vào binary; announcement qua UTF-8 stdin, tên giọng qua child environment. Không shell interpolation, không SSML, không network, không file tạm và không phát trực tiếp ra speaker.
- PCM s16le mono 24 kHz, tối đa 30 giây; output rỗng/lẻ byte/quá dài bị từ chối. Deadline bao gồm startup/pipe/exit; lỗi/timeout kill và reap child.
- Thêm kiểm thử cấu hình/PCM boundary, child exit/timeout/oversized output, Unicode/metacharacters, audio thật từ installed SAPI voice và missing voice → clip qua public provider port. Job Windows trong Rust CI chạy cùng tests.
- Sửa lỗi tích lũy thread sau timeout/manual reset: regression test trước sửa tạo 4 provider call còn treo, sau sửa chỉ 1; slot được dùng lại khi call cũ kết thúc.
- Validation 10.05: 24 unit tests và 1 regression integration test Voice Runtime; toàn workspace 406 test pass tại mốc này, fmt/Clippy sạch. SAPI thật cần chạy ngoài sandbox trong môi trường phát triển này; CI dùng Windows runner.
- Máy phát triển chỉ có David/Zira (`en-US`); kiểm thử đã dùng installed voice cụ thể. Chưa nghiệm thu chất lượng phát âm `vi-VN` hoặc luồng phát audio thật trong OBS.

## Giọng OneCore (2026-12-28)

Studio nhận cả giọng cài từ Windows Settings, gồm "Microsoft An" tiếng Việt. Trước đó các giọng này không hiện trong `System.Speech` nên Studio chỉ phát chime. Test đọc một câu thật bằng giọng OneCore có trên máy, kiểm đổi tần số 16, 22,05 và 48 kHz sang 24 kHz, file hỏng và danh sách giọng sai định dạng. Máy phát triển chưa có giọng tiếng Việt nên chưa nghe `Microsoft An`. [ADR 0062](../../../docs/decisions/0062-onecore-voices.md)

Xem [ADR 0026](../../../docs/decisions/0026-offline-windows-tts.md).

## Tài liệu liên quan

- [Voice Runtime plan](../PLAN.md)
- [OpenAI Realtime adapter](./03-openai-realtime.md)
- [Troubleshooting map](../../../docs/operations/TROUBLESHOOTING_MAP.md)
