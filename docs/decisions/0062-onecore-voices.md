# 0062 — Studio đọc được cả giọng OneCore của Windows

## Bối cảnh

[ADR 0026](./0026-offline-windows-tts.md) dùng `System.Speech`, nên Studio chỉ thấy giọng SAPI desktop. Windows Settings cài giọng loại OneCore, trong đó có giọng tiếng Việt "Microsoft An". Người dùng cài giọng này xong, Studio vẫn báo "âm thanh dự phòng" và phát chime.

## Quyết định

- `WindowsTts::installed_voices` liệt kê cả hai loại, mỗi giọng kèm `VoiceEngine` (`Desktop` hoặc `OneCore`). Một loại lỗi hoặc không có thì vẫn dùng loại kia.
- Giọng desktop đứng trước, nên máy đang có giọng SAPI `vi-VN` giữ nguyên lựa chọn. Quy tắc cũ không đổi: tự động chỉ nhận `vi-VN`, không đọc tiếng Việt bằng giọng tiếng Anh.
- Giọng OneCore được gọi qua `Windows.Media.SpeechSynthesis` trong cùng loại tiến trình PowerShell ẩn của ADR 0026: script tĩnh, văn bản qua stdin, không SSML, cùng deadline và giới hạn dữ liệu.
- OneCore trả WAV, thường 16 kHz. `speech_wav.rs` đọc header và đổi sang 24 kHz của contract bằng nội suy sinc có cửa sổ, vì nội suy tuyến tính làm rè âm "s".

## Phương án đã cân nhắc

- **Chép khóa registry của giọng OneCore sang SAPI:** cần quyền quản trị và sửa Windows của người dùng. Không chọn.
- **Crate `windows` gọi WinRT trực tiếp:** thêm dependency lớn và mất cách dừng một lần tổng hợp bị treo bằng việc tắt tiến trình. Không chọn.
- **Yêu cầu giọng SAPI tiếng Việt của bên thứ ba:** thêm chi phí và bước cài cho mỗi máy. Vẫn dùng được nếu đã có.

## Hệ quả

- Không thêm dependency và không cần mạng.
- Lúc mở, Studio dò thêm một danh sách trong cùng tiến trình đã có.
- Test chạy với giọng OneCore tiếng Anh. Chất lượng của "Microsoft An" cần người nghe theo [checklist](../operations/ACCEPTANCE_OBS_VOICE.md).

## Trạng thái

Chấp nhận (2026-12-28, work package 10.05).

## Tài liệu liên quan

- [ADR 0026 — Offline Windows TTS](./0026-offline-windows-tts.md)
- [Fallback 10.05](../../crates/voice-runtime/plans/05-fallback.md)
- [Microsoft: giọng theo ngôn ngữ](https://support.microsoft.com/en-us/Accessibility/windows/narrator/appendix-a-supported-languages-and-voices)
