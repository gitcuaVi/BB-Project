# 0026 — Offline Windows TTS qua tiến trình có deadline

## Context

Voice 10.05 cần giọng đọc offline khi chưa có OpenAI key hoặc provider cloud lỗi. `SpeechSynthesizer` đã là port blocking chạy ngoài Engine worker; output phải là PCM s16le mono 24 kHz theo contract 00.05. Workspace cấm unsafe code.

## Decision

- `WindowsTts` implement port hiện có bằng Windows PowerShell + .NET Framework `System.Speech`, không thêm crate dependency, không dùng network hoặc thiết bị phát âm thanh.
- Script cố định được nhúng trong binary. Text UTF-8 chỉ truyền qua stdin, tên voice qua biến môi trường child; không nội suy vào script, không dùng SSML. PowerShell chạy hidden, non-interactive, không load profile và dùng executable trong `SystemRoot` thay vì tìm qua PATH.
- Mặc định chỉ chọn installed voice `vi-VN`; embedding app có thể chọn tên giọng cụ thể. Thiếu voice trả `Unavailable` để `FallbackSynthesizer` dùng clip, không tự đổi sang tiếng Anh.
- Child trả raw PCM qua stdout, stderr bị loại bỏ để exception không lộ nội dung. Giới hạn output 1.440.000 byte; audio rỗng/lẻ byte/quá dài bị từ chối. Runtime hiện có đóng WAV canonical khi tạo artifact.
- Deadline dùng monotonic `Instant`, bao gồm startup, giao tiếp và exit. Timeout hoặc output quá lớn sẽ kill/reap child và kết thúc pipe reader. Không lưu announcement hay audio tạm xuống đĩa.
- Budget của adapter phải thấp hơn `FallbackSynthesizer.job_budget` (ví dụ 4 giây và 5 giây). Không hỗ trợ OS khác thì trả `Unavailable`.
- Fallback giữ tối đa một primary call đang sống, kể cả khi caller đã timeout. Call giữ slot đến khi return/unwind, do đó manual reset/cooldown không tích lũy thread provider bị treo.
- Synthesis không tự phát audio; dedup theo voice job và quyền chuyển state vẫn do queue/Engine sở hữu. Giữ nhãn synthetic/AI voice qua `is_ai_voice = true`.

## Alternatives

- Gọi COM trực tiếp: cần thêm dependency và cơ chế cancellation; API có thể yêu cầu unsafe. Chưa chọn cho fallback đầu tiên.
- Phát thẳng ra speaker: không tạo artifact cho OBS và bypass ACK. Không chọn.
- Dùng cloud TTS khác: cần credential/network, không đáp ứng offline fallback.

## Consequences

- Máy cần Windows PowerShell, .NET System.Speech và installed desktop voice; voice tiếng Việt phụ thuộc cấu hình máy. Không tự cài language pack hoặc thay execution policy.
- Tạo child mỗi job có chi phí startup, đổi lại timeout có thể dừng provider mà không để lại thread tổng hợp treo.
- Adapter được cắm bằng `Arc<dyn SpeechSynthesizer>` vào fallback và `CommandRuntime::spawn_with_voice`; composition/thiết lập voice trong Studio thuộc 08. Chưa thay CLI mặc định.
- CI bổ sung Windows voice job để chạy System.Speech thật; Linux tiếp tục chạy unit test portable và kiểm toàn workspace.

## Status

Accepted (2026-11-25, work package 10.05). [ADR 0062](./0062-onecore-voices.md) bổ sung giọng OneCore.

## Tài liệu liên quan

- [Fallback 10.05](../../crates/voice-runtime/plans/05-fallback.md)
- [Voice Runtime plan](../../crates/voice-runtime/PLAN.md)
- [Microsoft: SetOutputToAudioStream](https://learn.microsoft.com/en-us/dotnet/api/system.speech.synthesis.speechsynthesizer.setoutputtoaudiostream?view=netframework-4.8.1)
- [Microsoft: SelectVoice](https://learn.microsoft.com/en-us/dotnet/api/system.speech.synthesis.speechsynthesizer.selectvoice?view=netframework-4.8.1)
