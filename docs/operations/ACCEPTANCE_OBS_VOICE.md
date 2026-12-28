# Checklist nghiệm thu: OBS thật và giọng tiếng Việt thật

Dành cho người chạy nghiệm thu trên máy có OBS và có (hoặc sắp cài) giọng đọc tiếng Việt. Bài kiểm tự động không nghe được bằng tai và máy phát triển chỉ có giọng en-US, nên hai việc dưới đây cần người kiểm:

- Studio nói chuyện đúng với OBS thật (11.02, 11.03, 11.05).
- Giọng Windows `vi-VN` đọc người thắng đủ rõ và đủ nhanh (10.05).

Làm theo thứ tự. **Phần A là cổng chặn:** nếu không có giọng `vi-VN` mà Studio nhìn thấy thì phần giọng không thể đạt, dừng ở đó và xem mục "Nếu A không đạt".

## Chuẩn bị chung

| Việc | Cách làm |
|---|---|
| Bản Studio | `cargo build --manifest-path apps/studio/src-tauri/Cargo.toml` rồi chạy `apps\studio\src-tauri\target\debug\live-quiz-studio.exe --simulator`. Chế độ `--simulator` dùng dữ liệu riêng trong thư mục con `simulator`. |
| Thư mục dữ liệu | `%LOCALAPPDATA%\com.livequizstudio.desktop\` (Simulator: thư mục con `simulator`). Nhật ký ở `logs\studio.log`. |
| Bộ câu hỏi | Chọn một bộ đã cài trong hồ sơ Simulator (preflight cần). Không có Cloud thì cài bộ mẫu bằng `cargo run -p live-quiz-dev-pack` ([chạy local](./LOCAL_RUN.md)). |
| OBS | Bản 28 trở lên (WebSocket v5 có sẵn). Đã kiểm Browser Source trên 31.1.2. |
| Ghi kết quả | Điền bảng ở cuối tài liệu. Chụp ảnh hoặc ghi lại số đo ở các bước có chữ **[ghi]**. |

Hồ sơ Simulator và hồ sơ Live dùng hai mục Credential Manager khác nhau. Mật khẩu OBS lưu ở hồ sơ nào thì chỉ hồ sơ đó đọc được.

## A. Giọng tiếng Việt

### A1. Máy có giọng `vi-VN` mà Studio nhìn thấy không?

Studio dùng được cả hai loại giọng của Windows: giọng desktop (SAPI) và giọng OneCore cài từ Windows Settings, ví dụ "Microsoft An". Mở **Windows PowerShell** (không phải PowerShell 7) và liệt kê loại OneCore:

```powershell
$null = [Windows.Media.SpeechSynthesis.SpeechSynthesizer, Windows.Media.SpeechSynthesis, ContentType = WindowsRuntime]
[Windows.Media.SpeechSynthesis.SpeechSynthesizer]::AllVoices | Select-Object Language, DisplayName
```

- [ ] Có dòng `vi-VN`. **[ghi tên giọng]**
- [ ] Nếu chưa có: Settings → Time & language → Speech → Add voices → Vietnamese, chờ tải xong rồi chạy lại. Máy không có mục này thì thêm ngôn ngữ Vietnamese trước, kèm phần Text-to-speech. Vẫn không có dòng `vi-VN` thì chuyển xuống "Nếu A không đạt".

### A2. Nghe thử bằng chính giọng đó

Trong cùng cửa sổ Windows PowerShell:

```powershell
Add-Type -AssemblyName System.Runtime.WindowsRuntime
$null = [Windows.Media.SpeechSynthesis.SpeechSynthesisStream, Windows.Media.SpeechSynthesis, ContentType = WindowsRuntime]
$s = [Windows.Media.SpeechSynthesis.SpeechSynthesizer]::new()
$s.Voice = [Windows.Media.SpeechSynthesis.SpeechSynthesizer]::AllVoices | Where-Object Language -eq 'vi-VN' | Select-Object -First 1
$asTask = [System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object { $_.Name -eq 'AsTask' -and $_.IsGenericMethod -and $_.GetGenericArguments().Count -eq 1 -and $_.GetParameters().Count -eq 1 } | Select-Object -First 1
$speech = $asTask.MakeGenericMethod([Windows.Media.SpeechSynthesis.SpeechSynthesisStream]).Invoke($null, @($s.SynthesizeTextToStreamAsync('Đáp án đúng là LIGHTER. Người trả lời đúng nhanh nhất là Lan Anh, sau 2,4 giây. Có 12 người trả lời đúng.'))).Result
[System.Media.SoundPlayer]::new([System.IO.WindowsRuntimeStreamExtensions]::AsStreamForRead($speech)).PlaySync()
```
Chấm từng mục: Đạt / Chấp nhận được / Không đạt.

- [ ] Dấu thanh và phụ âm đúng, nghe ra tiếng Việt chứ không phải đọc chữ cái.
- [ ] Số thập phân "2,4 giây" đọc là "hai phẩy bốn", không đọc thành ngày tháng hay "hai bốn".
- [ ] Từ tiếng Anh trong đáp án (ví dụ LIGHTER) nghe được, không im lặng và không đọc từng chữ cái.
- [ ] Tên người chơi có dấu và tên ghép đọc được. Thử thêm: `Nguyễn Thị Ánh Tuyết`, `Đặng Quốc Việt`, `Bảo Ngọc 2k`.
- [ ] Tốc độ và âm lượng vừa phải để khán giả nghe ở nhịp livestream.

### A3. Studio nhận giọng này

- [ ] Mở Studio (không đặt `LQS_TTS_VOICE`). Từ menu khay chọn **Kiểm tra trước buổi live**: dòng "Giọng đọc" ghi **có giọng đọc** (không phải "đang dùng âm thanh dự phòng"). **[ghi]**
- [ ] Đặt `LQS_TTS_VOICE=off`, mở lại Studio: preflight quay về "âm thanh dự phòng". Bỏ biến này sau khi thử.
- [ ] Đặt `LQS_TTS_VOICE=<tên giọng không tồn tại>`: preflight vẫn báo "âm thanh dự phòng", Studio không lỗi.

### A4. Đọc người thắng trong một vòng thật

Dùng chế độ Simulator: **Bắt đầu phiên thử**, rồi **Chạy vòng thử** với câu trả lời đúng.

- [ ] Kết quả vòng được đọc bằng giọng tiếng Việt (không phải tiếng chuông). Có tên người thắng.
- [ ] **[ghi]** Thời gian từ lúc kết quả hiện trên Overlay đến lúc nghe tiếng đầu tiên. Mục tiêu dưới 5 giây (ngân sách tổng hợp của Studio); trên 5 giây nghĩa là Studio đã rơi về tiếng chuông.
- [ ] Vòng kết thúc bình thường sau khi đọc xong, không treo ở "đang công bố".
- [ ] Tên có ký tự lạ hoặc emoji không làm vòng lỗi: người thắng được đọc là "người chơi mã XXXX" khi tên không đọc được an toàn.
- [ ] Overlay hiện nhãn **"Giọng đọc do AI tạo"** khi giọng đang bật. Đây là tiêu chí của module Voice; nếu không thấy nhãn thì ghi là lỗi.

### Nếu A không đạt

| Tình huống | Cách xử lý |
|---|---|
| Không cài được giọng `vi-VN` nào của Windows | Cài một giọng SAPI5 tiếng Việt của bên thứ ba, hoặc dùng 10.03 (OpenAI) khi có khóa. Không dùng giọng en-US cho tiếng Việt. Ghi kết quả vào bảng để chốt hướng với người phụ trách sản phẩm. |
| Có giọng nhưng chất lượng "Không đạt" ở A2 | Ghi rõ mục nào hỏng. Giọng chỉ cần chấp nhận được cho bản đầu; phần còn lại giữ chime làm dự phòng. |
| Preflight báo dự phòng dù A1 có giọng | Xem `logs\studio.log` và chạy lại script A1 dưới cùng tài khoản Windows với Studio. |

## B. OBS thật

Test tự động `obs_real` đã kiểm phần kết nối, hạ và trả nhạc, sự cố Studio bị tắt đột ngột và OBS bị tắt rồi mở lại với OBS 31.1.2 ([kết quả](../../crates/obs-integration/plans/05-studio-wiring.md)). Các bước dưới đây kiểm phần test không thấy: cửa sổ Studio, mật khẩu trong Credential Manager và tai người nghe.

### B1. Bật WebSocket và dựng scene

- [ ] OBS → Tools → WebSocket Server Settings: bật server, cổng `4455`, bật xác thực và đặt mật khẩu mạnh (nên tự sinh bằng **Generate Password**). **[ghi cổng]**
- [ ] Scene có Browser Source 1080 × 1920 dán URL từ nút **Sao chép URL cho OBS**, bật `Control audio via OBS`, tắt "Shutdown source when not visible" và "Refresh browser when scene becomes active".
- [ ] Có một nguồn âm thanh nhạc nền (Media Source hoặc Audio Input Capture) đặt tên cố định, ví dụ `Music`, đang phát nhạc liên tục.
- [ ] Đặt mức nhạc về một giá trị dễ đọc, ví dụ −10 dB (Mixer → bánh răng → Advanced Audio Properties). **[ghi mức gốc]**
- [ ] Nút **Kiểm tra kết nối** của Browser Source trong Studio báo đã kết nối, và trang kiểm hình–âm phát tiếng qua mixer OBS.

### B2. Kết nối từ Studio

Ở màn hình **Kết nối**, panel **Kết nối OBS**: cổng, tên nguồn nhạc (`Music`), mức nhạc khi đọc kết quả (ví dụ −25 dB), mật khẩu.

- [ ] Kết nối đúng: trạng thái ghi "Đã kết nối OBS <phiên bản>". **[ghi phiên bản]** Ô mật khẩu được xóa, placeholder ghi "Đã lưu".
- [ ] Sai mật khẩu: báo "OBS từ chối mật khẩu". Nhập lại đúng thì kết nối được.
- [ ] Để trống mật khẩu khi OBS đang yêu cầu (chạy trên hồ sơ chưa lưu mật khẩu): báo cần mật khẩu.
- [ ] Tên nguồn sai: báo "OBS không có nguồn âm thanh với tên này" và mức nhạc không đổi.
- [ ] Tắt OBS rồi bấm kết nối: báo không kết nối được OBS, hướng dẫn mở OBS và bật WebSocket.
- [ ] Đổi cổng trong OBS rồi kết nối với cổng cũ: báo không kết nối được. Kết nối với cổng mới thì được.

### B3. Hạ và khôi phục nhạc

Chạy vòng thử như A4, đồng thời nhìn thanh mixer của `Music`.

- [ ] Khi kết quả hiện, mức `Music` hạ về mức đã đặt (−25 dB). **[ghi độ trễ từ lúc kết quả hiện đến lúc nhạc nhỏ lại]**
- [ ] Nhạc vẫn nhỏ trong lúc giọng đọc phát và giọng nghe rõ trên mixer OBS (thanh của Browser Source nhảy, không bị chồng tiếng).
- [ ] Sau khi đọc xong, `Music` về đúng mức gốc (−10 dB), không lệch.
- [ ] Hủy giọng giữa chừng (nút hủy giọng của vòng): nhạc về mức gốc ngay.
- [ ] Mute khẩn cấp giữa chừng: nhạc về mức gốc, bỏ mute không tự phát lại.
- [ ] Chạy ba vòng liên tiếp: mức gốc không trôi (không bị ghi đè bằng mức đã hạ).
- [ ] Người vận hành tự kéo fader trong lúc đang hạ rồi chờ hết vòng: nhạc về **mức gốc đã lưu**, không về mức vừa kéo (hành vi đã ghi ở ADR 0058, mục 7). Xác nhận hành vi này chấp nhận được khi vận hành.

### B4. Sự cố

- [ ] **Tắt Studio đột ngột khi đang hạ nhạc.** Bắt đầu một vòng, khi nhạc đang nhỏ thì Task Manager → End task `live-quiz-studio.exe`. Nhạc kẹt thấp. Mở lại Studio (cùng hồ sơ, đã từng kết nối thành công nên có cài đặt và mật khẩu đã lưu): trong vài giây nhạc về mức gốc, `studio.log` có dòng `OBS music level restored after an unfinished duck`. **[ghi thời gian]**
- [ ] Giống trên nhưng chưa lưu cài đặt (xóa `obs-settings.json`): Studio không tự chạm OBS. Bấm **Kết nối OBS** thì nhạc về mức gốc.
- [ ] **Tắt OBS khi đang kết nối** (lúc nhàn rỗi). Trong khoảng 10 giây panel báo "Studio đang thử nối lại". Mở OBS lại: Studio tự nối lại trong tối đa 30 giây, panel trở về "Đã kết nối". Không phải bấm gì.
- [ ] Sau khi tự nối lại, chạy một vòng: nhạc vẫn hạ và khôi phục đúng.
- [ ] **Tắt OBS giữa lúc đang đọc kết quả.** OBS ghi mức đã hạ khi thoát, nên khi mở lại nhạc đang nhỏ. Sau khi Studio tự nối lại, nhạc về mức gốc từ journal. **[ghi]**
- [ ] Bấm **Ngắt kết nối** khi đang tự nối lại: Studio dừng thử, panel không còn "đang thử nối lại".
- [ ] **Thoát Studio từ menu khay khi đang hạ nhạc:** nhạc về mức gốc trước khi cửa sổ đóng.

### B5. An toàn

- [ ] Studio không bắt đầu hay dừng stream/ghi hình trong bất kỳ bước nào ở trên (OBS vẫn "Start Streaming", không có chấm đỏ).
- [ ] `logs\studio.log` không chứa mật khẩu OBS. Kiểm: `Select-String -Path "$env:LOCALAPPDATA\com.livequizstudio.desktop\logs\studio.log" -Pattern '<mật khẩu>'` không có kết quả.
- [ ] `obs-settings.json` chỉ có cổng, tên nguồn và mức dB, không có mật khẩu.
- [ ] Mật khẩu nằm trong Credential Manager (mục `…/secret-v1/<live|simulator>/obs_websocket_password`), và không có chỗ nào trong cửa sổ Studio hiện lại được nó.
- [ ] OBS đặt WebSocket nghe trên mọi địa chỉ: Studio vẫn chỉ nối `127.0.0.1`.

## C. Cả hai cùng lúc

- [ ] Chạy 10 vòng thử liên tiếp với OBS kết nối và giọng tiếng Việt: không vòng nào kẹt, mức nhạc luôn về gốc, giọng không bị cắt đầu câu.
- [ ] Chạy 30 phút ở trạng thái rảnh rồi một vòng: nhịp kiểm tra không làm OBS giật hay tăng CPU đáng kể, vòng vẫn đúng.
- [ ] Đưa Overlay vào OBS Browser Source như một buổi live thật. Nghe thử toàn bộ qua đường ra của OBS (không qua loa Windows) và ghi lại một đoạn ngắn để người phụ trách nghe.

## Bảng kết quả

Điền và gửi lại để cập nhật [IMPLEMENTATION_INDEX](../../IMPLEMENTATION_INDEX.md) cùng plan của module 10 và 11.

| Mục | Kết quả (Đạt / Không đạt / Bỏ qua) | Số đo hoặc ghi chú |
|---|---|---|
| A1 giọng `vi-VN` có trên máy | | Tên giọng: |
| A2 chất lượng nghe | | |
| A3 preflight nhận giọng | | |
| A4 đọc người thắng, thời gian tới tiếng đầu | | giây |
| A4 nhãn giọng AI trên Overlay | | |
| B1–B2 kết nối, các lỗi | | Phiên bản OBS: |
| B3 hạ và khôi phục nhạc | | Độ trễ hạ: ms |
| B4 tắt Studio đột ngột | | Thời gian sửa: giây |
| B4 tắt OBS và tự nối lại | | Thời gian nối lại: giây |
| B5 an toàn | | |
| C chạy dài | | |

## Tài liệu liên quan

- [OBS Integration](../../crates/obs-integration/PLAN.md)
- [11.05 — Nối OBS vào Studio](../../crates/obs-integration/plans/05-studio-wiring.md)
- [ADR 0058 — OBS WebSocket và ducking](../decisions/0058-obs-websocket-and-ducking.md)
- [Voice Runtime](../../crates/voice-runtime/PLAN.md)
- [08.02q — Thiết lập OBS Browser Source](../../apps/studio/plans/02q-obs-browser-source-setup.md)
- [Bản đồ xử lý sự cố](./TROUBLESHOOTING_MAP.md)
